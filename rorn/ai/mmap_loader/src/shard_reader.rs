use std::fs;
use std::path::Path;

pub const SHARD_MAGIC: [u8; 4] = [0x52, 0x53, 0x48, 0x44]; // "RSHD"
pub const SHARD_VERSION: u16 = 1;
pub const SHARD_HEADER_SIZE: usize = 28;
pub const FLAG_CRC32_ENABLED: u8 = 0x01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantTag {
    F32 = 1,
    Q8_0 = 2,
    Q4_0 = 3,
}

impl QuantTag {
    pub fn from_u8(value: u8) -> Result<Self, &'static str> {
        match value {
            1 => Ok(QuantTag::F32),
            2 => Ok(QuantTag::Q8_0),
            3 => Ok(QuantTag::Q4_0),
            _ => Err("unsupported shard quantization tag"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            QuantTag::F32 => "f32",
            QuantTag::Q8_0 => "q8_0",
            QuantTag::Q4_0 => "q4_0",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardHeader {
    pub version: u16,
    pub quant: QuantTag,
    pub flags: u8,
    pub param_delta: u64,
    pub payload_len: u64,
    pub crc32: u32,
}

impl ShardHeader {
    /// Parses and validates a 28-byte `.rshard` header and optional payload CRC-32.
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < SHARD_HEADER_SIZE {
            return Err("shard shorter than 28-byte RSHD header");
        }
        if bytes[0..4] != SHARD_MAGIC {
            return Err("invalid shard magic bytes (expected 'RSHD')");
        }

        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != SHARD_VERSION {
            return Err("unsupported .rshard format version");
        }
        let quant = QuantTag::from_u8(bytes[6])?;
        let flags = bytes[7];
        let param_delta = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let payload_len = u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        let crc32 = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);

        let payload_usize = usize::try_from(payload_len).map_err(|_| "payload_len overflow")?;
        let payload_end = SHARD_HEADER_SIZE
            .checked_add(payload_usize)
            .ok_or("shard size overflow")?;
        if payload_end > bytes.len() {
            return Err("truncated .rshard payload");
        }
        if payload_end < bytes.len() {
            return Err("unexpected trailing bytes after .rshard payload");
        }

        if flags & FLAG_CRC32_ENABLED != 0 {
            let actual = crc32_ieee(&bytes[SHARD_HEADER_SIZE..payload_end]);
            if actual != crc32 {
                return Err("shard payload CRC-32 mismatch");
            }
        }

        Ok(Self {
            version,
            quant,
            flags,
            param_delta,
            payload_len,
            crc32,
        })
    }

    /// Encodes a complete `.rshard` byte buffer with header and CRC-32 enabled.
    pub fn encode_with_payload(quant: QuantTag, param_delta: u64, payload: &[u8]) -> Vec<u8> {
        let checksum = crc32_ieee(payload);
        let mut out = Vec::with_capacity(SHARD_HEADER_SIZE + payload.len());
        out.extend_from_slice(&SHARD_MAGIC);
        out.extend_from_slice(&SHARD_VERSION.to_le_bytes());
        out.push(quant as u8);
        out.push(FLAG_CRC32_ENABLED);
        out.extend_from_slice(&param_delta.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(payload);
        out
    }
}

/// Bounds-checked slice read inside a validated shard payload.
pub fn read_payload_slice<'a>(
    bytes: &'a [u8],
    header: &ShardHeader,
    offset: usize,
    len: usize,
) -> Result<&'a [u8], &'static str> {
    let payload_len = usize::try_from(header.payload_len).map_err(|_| "payload_len overflow")?;
    let rel_end = offset
        .checked_add(len)
        .ok_or("payload slice offset overflow")?;
    if rel_end > payload_len {
        return Err("payload slice out of bounds");
    }
    let abs_start = SHARD_HEADER_SIZE
        .checked_add(offset)
        .ok_or("payload absolute start overflow")?;
    let abs_end = SHARD_HEADER_SIZE
        .checked_add(rel_end)
        .ok_or("payload absolute end overflow")?;
    bytes
        .get(abs_start..abs_end)
        .ok_or("shard buffer shorter than requested slice")
}

/// Selected read-only shard backing strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingMode {
    /// Unix read-only backing path (uses safe buffered fallback until raw mmap is enabled).
    UnixBufferedFallback,
    /// Windows read-only backing path (uses safe buffered fallback until CreateFileMapping is enabled).
    WindowsBufferedFallback,
    /// Portable read-only buffered fallback for Wasm / freestanding targets.
    PortableBufferedFallback,
}

pub fn active_mapping_mode() -> MappingMode {
    #[cfg(unix)]
    {
        MappingMode::UnixBufferedFallback
    }
    #[cfg(windows)]
    {
        MappingMode::WindowsBufferedFallback
    }
    #[cfg(not(any(unix, windows)))]
    {
        MappingMode::PortableBufferedFallback
    }
}

/// Read-only validated shard handle.
#[derive(Debug, Clone)]
pub struct ShardReader {
    header: ShardHeader,
    bytes: Vec<u8>,
    mode: MappingMode,
}

impl ShardReader {
    /// Opens, reads, and validates a `.rshard` file from disk using a read-only zero-`unsafe` path.
    pub fn open_readonly(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path)
            .map_err(|e| format!("failed to read shard '{}': {}", path.display(), e))?;
        let header = ShardHeader::parse(&bytes).map_err(|e| e.to_string())?;
        Ok(Self {
            header,
            bytes,
            mode: active_mapping_mode(),
        })
    }

    pub fn header(&self) -> &ShardHeader {
        &self.header
    }

    pub fn mode(&self) -> MappingMode {
        self.mode
    }

    pub fn read_slice(&self, offset: usize, len: usize) -> Result<&[u8], &'static str> {
        read_payload_slice(&self.bytes, &self.header, offset, len)
    }
}

/// Zero-dependency IEEE CRC-32 checksum (reflected polynomial `0xEDB88320`).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
