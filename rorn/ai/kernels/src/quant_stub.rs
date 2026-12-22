pub const Q8_0_BLOCK_SIZE: usize = 32;
pub const Q8_0_BLOCK_BYTES: usize = 4 + Q8_0_BLOCK_SIZE; // f32 scale (4B) + 32 x i8 (32B) = 36B
pub const Q4_0_BLOCK_BYTES: usize = 2 + (Q8_0_BLOCK_SIZE / 2); // f16 scale (2B) + 16B packed = 18B

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Q8Block {
    pub scale: f32,
    pub values: [i8; Q8_0_BLOCK_SIZE],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RamComparison {
    pub f32_bytes: u64,
    pub q8_0_bytes: u64,
    pub q4_0_bytes: u64,
}

/// Quantizes up to 32 `f32` weights into a compact `q8_0`-style block (36 bytes vs 128 bytes).
/// Non-finite inputs (`NaN`, `inf`) are sanitized to `0.0` so outputs remain finite.
pub fn quantize_block_i8(input: &[f32]) -> Q8Block {
    let mut sanitized = [0.0f32; Q8_0_BLOCK_SIZE];
    let mut max_abs = 0.0f32;

    for (dst, &src) in sanitized.iter_mut().zip(input.iter()) {
        let v = if src.is_finite() { src } else { 0.0 };
        *dst = v;
        let a = v.abs();
        if a > max_abs {
            max_abs = a;
        }
    }

    let scale = if max_abs == 0.0 {
        1.0
    } else {
        max_abs / 127.0
    };
    let inv_scale = 1.0 / scale;

    let mut values = [0i8; Q8_0_BLOCK_SIZE];
    for i in 0..Q8_0_BLOCK_SIZE {
        let q = (sanitized[i] * inv_scale).round().clamp(-127.0, 127.0);
        values[i] = q as i8;
    }

    Q8Block { scale, values }
}

/// Computes an approximate dot product directly over two quantized `q8_0` blocks.
pub fn dequantize_dot_approx(a: &Q8Block, b: &Q8Block) -> f32 {
    let mut acc: i32 = 0;
    for i in 0..Q8_0_BLOCK_SIZE {
        acc += (a.values[i] as i32) * (b.values[i] as i32);
    }
    let result = (acc as f32) * a.scale * b.scale;
    if result.is_finite() {
        result
    } else {
        0.0
    }
}

/// Estimates raw weight RAM footprint comparing `f32`, `q8_0`, and `q4_0` block layouts.
pub fn estimate_ram(param_count: u64) -> RamComparison {
    let blocks = if param_count == 0 {
        0
    } else {
        (param_count - 1) / (Q8_0_BLOCK_SIZE as u64) + 1
    };
    RamComparison {
        f32_bytes: param_count.saturating_mul(4),
        q8_0_bytes: blocks.saturating_mul(Q8_0_BLOCK_BYTES as u64),
        q4_0_bytes: blocks.saturating_mul(Q4_0_BLOCK_BYTES as u64),
    }
}
