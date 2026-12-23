use crate::kernels::quant_stub::{
    dequantize_dot_approx, quantize_block_i8, Q8Block, Q8_0_BLOCK_BYTES, Q8_0_BLOCK_SIZE,
};
use crate::mmap_loader::shard_reader::{QuantTag, ShardHeader, ShardReader};
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TensorError {
    RankMismatch,
    ShapeOverflow,
    ShapeOutOfBounds { required: usize, available: usize },
    IndexRankMismatch,
    IndexOutOfBounds { axis: usize, index: usize, size: usize },
    Shard(String),
    UnsupportedQuantization(QuantTagName),
    InvalidF32Payload,
    InvalidQuantizedPayload,
    VectorRankRequired,
    VectorLengthMismatch { left: usize, right: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantTagName {
    F32,
    Q8_0,
    Q4_0,
}

impl fmt::Display for TensorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RankMismatch => formatter.write_str("shape and stride ranks differ"),
            Self::ShapeOverflow => formatter.write_str("tensor shape or stride arithmetic overflow"),
            Self::ShapeOutOfBounds {
                required,
                available,
            } => write!(
                formatter,
                "tensor shape requires {} elements but backing data has {}",
                required, available
            ),
            Self::IndexRankMismatch => formatter.write_str("tensor index rank differs from shape rank"),
            Self::IndexOutOfBounds { axis, index, size } => write!(
                formatter,
                "tensor index {} is out of bounds for axis {} of size {}",
                index, axis, size
            ),
            Self::Shard(message) => write!(formatter, "invalid .rshard tensor: {}", message),
            Self::UnsupportedQuantization(tag) => {
                write!(formatter, "unsupported tensor quantization tag: {:?}", tag)
            }
            Self::InvalidF32Payload => {
                formatter.write_str(".rshard f32 payload length does not match tensor shape")
            }
            Self::InvalidQuantizedPayload => {
                formatter.write_str(".rshard q8_0 payload is malformed")
            }
            Self::VectorRankRequired => formatter.write_str("quantized dot requires rank-one tensors"),
            Self::VectorLengthMismatch { left, right } => write!(
                formatter,
                "quantized dot vector lengths differ: {} and {}",
                left, right
            ),
        }
    }
}

impl std::error::Error for TensorError {}

#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    data: Vec<f32>,
    shape: Vec<usize>,
    strides: Vec<usize>,
}

impl Tensor {
    pub fn from_vec(data: Vec<f32>, shape: Vec<usize>) -> Result<Self, TensorError> {
        let expected = element_count(&shape)?;
        if expected != data.len() {
            return Err(TensorError::ShapeOutOfBounds {
                required: expected,
                available: data.len(),
            });
        }
        let strides = contiguous_strides(&shape)?;
        Ok(Self {
            data,
            shape,
            strides,
        })
    }

    pub fn from_rshard(bytes: &[u8], shape: Vec<usize>) -> Result<Self, TensorError> {
        let header = ShardHeader::parse(bytes).map_err(|error| TensorError::Shard(error.into()))?;
        if header.quant != QuantTag::F32 {
            return Err(TensorError::UnsupportedQuantization(quant_tag_name(
                header.quant,
            )));
        }
        let count = u64::try_from(element_count(&shape)?).map_err(|_| TensorError::ShapeOverflow)?;
        if header.param_delta != count {
            return Err(TensorError::InvalidF32Payload);
        }
        let payload_len =
            usize::try_from(header.payload_len).map_err(|_| TensorError::ShapeOverflow)?;
        let payload = bytes
            .get(crate::mmap_loader::SHARD_HEADER_SIZE..)
            .and_then(|bytes| bytes.get(..payload_len))
            .ok_or(TensorError::InvalidF32Payload)?;
        Self::from_f32_payload(payload, shape)
    }

    pub fn open_rshard(path: impl AsRef<Path>, shape: Vec<usize>) -> Result<Self, TensorError> {
        let reader = ShardReader::open_readonly(path.as_ref())
            .map_err(|error| TensorError::Shard(error.to_string()))?;
        if reader.header().quant != QuantTag::F32 {
            return Err(TensorError::UnsupportedQuantization(quant_tag_name(
                reader.header().quant,
            )));
        }
        let payload_len = usize::try_from(reader.header().payload_len)
            .map_err(|_| TensorError::ShapeOverflow)?;
        let payload = reader
            .read_slice(0, payload_len)
            .map_err(|error| TensorError::Shard(error.into()))?;
        Self::from_f32_payload(payload, shape)
    }

    fn from_f32_payload(payload: &[u8], shape: Vec<usize>) -> Result<Self, TensorError> {
        let count = element_count(&shape)?;
        let expected_bytes = count.checked_mul(4).ok_or(TensorError::ShapeOverflow)?;
        if payload.len() != expected_bytes {
            return Err(TensorError::InvalidF32Payload);
        }
        let data = payload
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
        Self::from_vec(data, shape)
    }

    pub fn view(&self) -> TensorView<'_> {
        TensorView {
            data: &self.data,
            shape: &self.shape,
            strides: &self.strides,
        }
    }

    pub fn shape(&self) -> &[usize] {
        &self.shape
    }

    pub fn strides(&self) -> &[usize] {
        &self.strides
    }

    pub fn data(&self) -> &[f32] {
        &self.data
    }

    pub fn encode_f32_rshard(&self) -> Result<Vec<u8>, TensorError> {
        let param_delta =
            u64::try_from(self.data.len()).map_err(|_| TensorError::ShapeOverflow)?;
        let mut payload = Vec::with_capacity(
            self.data
                .len()
                .checked_mul(4)
                .ok_or(TensorError::ShapeOverflow)?,
        );
        for value in &self.data {
            payload.extend_from_slice(&value.to_le_bytes());
        }
        Ok(ShardHeader::encode_with_payload(
            QuantTag::F32,
            param_delta,
            &payload,
        ))
    }

    pub fn encode_q8_rshard(&self) -> Result<Vec<u8>, TensorError> {
        encode_q8_rshard(&self.data)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TensorView<'a> {
    data: &'a [f32],
    shape: &'a [usize],
    strides: &'a [usize],
}

impl<'a> TensorView<'a> {
    pub fn new(
        data: &'a [f32],
        shape: &'a [usize],
        strides: &'a [usize],
    ) -> Result<Self, TensorError> {
        if shape.len() != strides.len() {
            return Err(TensorError::RankMismatch);
        }
        let required = required_storage(shape, strides)?;
        if required > data.len() {
            return Err(TensorError::ShapeOutOfBounds {
                required,
                available: data.len(),
            });
        }
        Ok(Self {
            data,
            shape,
            strides,
        })
    }

    pub fn shape(self) -> &'a [usize] {
        self.shape
    }

    pub fn get(self, indices: &[usize]) -> Result<f32, TensorError> {
        if indices.len() != self.shape.len() {
            return Err(TensorError::IndexRankMismatch);
        }
        let mut offset = 0usize;
        for (axis, ((&index, &size), &stride)) in indices
            .iter()
            .zip(self.shape)
            .zip(self.strides)
            .enumerate()
        {
            if index >= size {
                return Err(TensorError::IndexOutOfBounds { axis, index, size });
            }
            offset = offset
                .checked_add(index.checked_mul(stride).ok_or(TensorError::ShapeOverflow)?)
                .ok_or(TensorError::ShapeOverflow)?;
        }
        self.data.get(offset).copied().ok_or(TensorError::ShapeOutOfBounds {
            required: offset.saturating_add(1),
            available: self.data.len(),
        })
    }

    pub fn vector(self) -> Result<Vec<f32>, TensorError> {
        if self.shape.len() != 1 {
            return Err(TensorError::VectorRankRequired);
        }
        (0..self.shape[0])
            .map(|index| self.get(&[index]))
            .collect()
    }
}

pub fn quantize_q8(values: &[f32]) -> Vec<Q8Block> {
    values
        .chunks(32)
        .map(quantize_block_i8)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Q8Tensor {
    original_len: usize,
    blocks: Vec<Q8Block>,
}

impl Q8Tensor {
    pub fn from_rshard(bytes: &[u8]) -> Result<Self, TensorError> {
        let header = ShardHeader::parse(bytes).map_err(|error| TensorError::Shard(error.into()))?;
        if header.quant != QuantTag::Q8_0 {
            return Err(TensorError::UnsupportedQuantization(quant_tag_name(
                header.quant,
            )));
        }
        let original_len =
            usize::try_from(header.param_delta).map_err(|_| TensorError::ShapeOverflow)?;
        let block_count = block_count(original_len);
        let expected = block_count
            .checked_mul(Q8_0_BLOCK_BYTES)
            .ok_or(TensorError::ShapeOverflow)?;
        if usize::try_from(header.payload_len).ok() != Some(expected) {
            return Err(TensorError::InvalidQuantizedPayload);
        }
        let payload = bytes
            .get(crate::mmap_loader::SHARD_HEADER_SIZE..)
            .and_then(|bytes| bytes.get(..expected))
            .ok_or(TensorError::InvalidQuantizedPayload)?;
        let mut blocks = Vec::with_capacity(block_count);
        for chunk in payload.chunks_exact(Q8_0_BLOCK_BYTES) {
            let scale = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            if !scale.is_finite() || scale <= 0.0 {
                return Err(TensorError::InvalidQuantizedPayload);
            }
            let mut values = [0i8; Q8_0_BLOCK_SIZE];
            for (value, byte) in values.iter_mut().zip(&chunk[4..]) {
                *value = *byte as i8;
            }
            blocks.push(Q8Block { scale, values });
        }
        Ok(Self {
            original_len,
            blocks,
        })
    }

    pub fn dequantize(&self) -> Vec<f32> {
        self.blocks
            .iter()
            .flat_map(|block| {
                block
                    .values
                    .iter()
                    .map(move |value| *value as f32 * block.scale)
            })
            .take(self.original_len)
            .collect()
    }

    pub fn blocks(&self) -> &[Q8Block] {
        &self.blocks
    }

    pub fn original_len(&self) -> usize {
        self.original_len
    }
}

pub fn encode_q8_rshard(values: &[f32]) -> Result<Vec<u8>, TensorError> {
    let param_delta = u64::try_from(values.len()).map_err(|_| TensorError::ShapeOverflow)?;
    let blocks = quantize_q8(values);
    let payload_len = blocks
        .len()
        .checked_mul(Q8_0_BLOCK_BYTES)
        .ok_or(TensorError::ShapeOverflow)?;
    let mut payload = Vec::with_capacity(payload_len);
    for block in blocks {
        payload.extend_from_slice(&block.scale.to_le_bytes());
        payload.extend(block.values.into_iter().map(|value| value as u8));
    }
    Ok(ShardHeader::encode_with_payload(
        QuantTag::Q8_0,
        param_delta,
        &payload,
    ))
}

pub fn quantized_dot(left: TensorView<'_>, right: TensorView<'_>) -> Result<f32, TensorError> {
    if left.shape.len() != 1 || right.shape.len() != 1 {
        return Err(TensorError::VectorRankRequired);
    }
    if left.shape[0] != right.shape[0] {
        return Err(TensorError::VectorLengthMismatch {
            left: left.shape[0],
            right: right.shape[0],
        });
    }
    let left_blocks = quantize_q8(&left.vector()?);
    let right_blocks = quantize_q8(&right.vector()?);
    Ok(left_blocks
        .iter()
        .zip(&right_blocks)
        .map(|(left, right)| dequantize_dot_approx(left, right))
        .sum())
}

fn element_count(shape: &[usize]) -> Result<usize, TensorError> {
    shape
        .iter()
        .try_fold(1usize, |count, dimension| {
            count.checked_mul(*dimension).ok_or(TensorError::ShapeOverflow)
        })
}

fn block_count(element_count: usize) -> usize {
    if element_count == 0 {
        0
    } else {
        (element_count - 1) / Q8_0_BLOCK_SIZE + 1
    }
}

fn contiguous_strides(shape: &[usize]) -> Result<Vec<usize>, TensorError> {
    let mut strides = vec![1; shape.len()];
    let mut stride = 1usize;
    for axis in (0..shape.len()).rev() {
        strides[axis] = stride;
        stride = stride
            .checked_mul(shape[axis])
            .ok_or(TensorError::ShapeOverflow)?;
    }
    Ok(strides)
}

fn required_storage(shape: &[usize], strides: &[usize]) -> Result<usize, TensorError> {
    if shape.iter().any(|dimension| *dimension == 0) {
        return Ok(0);
    }
    let max_offset = shape
        .iter()
        .zip(strides)
        .try_fold(0usize, |offset, (dimension, stride)| {
            let last_index = dimension - 1;
            offset
                .checked_add(
                    last_index
                        .checked_mul(*stride)
                        .ok_or(TensorError::ShapeOverflow)?,
                )
                .ok_or(TensorError::ShapeOverflow)
        })?;
    max_offset.checked_add(1).ok_or(TensorError::ShapeOverflow)
}

fn quant_tag_name(tag: QuantTag) -> QuantTagName {
    match tag {
        QuantTag::F32 => QuantTagName::F32,
        QuantTag::Q8_0 => QuantTagName::Q8_0,
        QuantTag::Q4_0 => QuantTagName::Q4_0,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        encode_q8_rshard, quantized_dot, Q8Tensor, Tensor, TensorError, TensorView,
    };
    use crate::mmap_loader::shard_reader::{QuantTag, ShardHeader};

    #[test]
    fn tensor_views_validate_shapes_strides_and_indices() {
        let values = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let view = TensorView::new(&values, &[2, 3], &[3, 1]).expect("valid view");
        assert_eq!(view.get(&[1, 2]), Ok(5.0));
        assert!(matches!(
            TensorView::new(&values, &[2, 3], &[4, 1]),
            Err(TensorError::ShapeOutOfBounds { .. })
        ));
        assert!(matches!(
            view.get(&[2, 0]),
            Err(TensorError::IndexOutOfBounds { axis: 0, .. })
        ));
        assert!(matches!(
            TensorView::new(&values, &[2], &[1, 1]),
            Err(TensorError::RankMismatch)
        ));
    }

    #[test]
    fn f32_shards_verify_crc_and_shape_before_exposing_tensor_data() {
        let payload = [1.0f32, -2.0, 3.5]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        let shard = ShardHeader::encode_with_payload(QuantTag::F32, 3, &payload);
        let tensor = Tensor::from_rshard(&shard, vec![3]).expect("valid shard tensor");
        assert_eq!(tensor.data(), &[1.0, -2.0, 3.5]);
        let encoded = tensor.encode_f32_rshard().expect("encode f32 shard");
        assert_eq!(
            Tensor::from_rshard(&encoded, vec![3])
                .expect("decode f32 shard")
                .data(),
            tensor.data()
        );
        assert!(matches!(
            Tensor::from_rshard(&shard, vec![2]),
            Err(TensorError::InvalidF32Payload)
        ));

        let mut corrupted = shard;
        *corrupted.last_mut().expect("payload") ^= 1;
        assert!(matches!(
            Tensor::from_rshard(&corrupted, vec![3]),
            Err(TensorError::Shard(message)) if message.contains("CRC-32 mismatch")
        ));
    }

    #[test]
    fn opens_a_crc_verified_shard_from_disk() {
        let tensor = Tensor::from_vec(vec![0.5, 1.5], vec![2]).expect("valid tensor");
        let shard = tensor.encode_f32_rshard().expect("encode shard");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rorn-tensor-{}-{}.rshard",
            std::process::id(),
            nonce
        ));
        rorn_runtime::stdlib::fs::write_atomic(&path, &shard).expect("write shard atomically");
        let opened = Tensor::open_rshard(&path, vec![2]).expect("open validated shard");
        std::fs::remove_file(path).expect("remove shard fixture");
        assert_eq!(opened.data(), &[0.5, 1.5]);
    }

    #[test]
    fn quantized_dot_checks_shapes_before_kernel_invocation() {
        let left_data = [1.0, 2.0, 3.0];
        let right_data = [4.0, 5.0];
        let left = TensorView::new(&left_data, &[3], &[1]).expect("left view");
        let right = TensorView::new(&right_data, &[2], &[1]).expect("right view");
        assert!(matches!(
            quantized_dot(left, right),
            Err(TensorError::VectorLengthMismatch { left: 3, right: 2 })
        ));
    }

    #[test]
    fn q8_shard_round_trip_preserves_length_and_validates_crc() {
        let values = (0..35).map(|value| value as f32 - 17.0).collect::<Vec<_>>();
        let encoded = encode_q8_rshard(&values).expect("encode q8 shard");
        let decoded = Q8Tensor::from_rshard(&encoded).expect("decode q8 shard");
        assert_eq!(decoded.original_len(), values.len());
        assert_eq!(decoded.dequantize().len(), values.len());
        assert_eq!(decoded.blocks().len(), 2);

        let mut corrupted = encoded;
        *corrupted.last_mut().expect("payload") ^= 1;
        assert!(matches!(
            Q8Tensor::from_rshard(&corrupted),
            Err(TensorError::Shard(message)) if message.contains("CRC-32 mismatch")
        ));
    }
}