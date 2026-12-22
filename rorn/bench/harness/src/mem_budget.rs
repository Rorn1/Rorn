#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RamComparison {
    pub params: u64,
    pub fp32_bytes: u64,
    pub quantized_bytes: u64,
    pub effective_ratio: f64,
    pub within_10x_target: bool,
}

/// Estimates honest effective RAM compression against an `f32` baseline, explicitly accounting
/// for KV-cache and runtime overhead bytes.
///
/// `within_10x_target` is `true` only when `quantized_bytes > 0` and
/// `fp32_bytes / quantized_bytes >= 10.0`.
pub fn estimate_ram_ratio(
    params: u64,
    bytes_per_quant_param: f64,
    kv_overhead_bytes: u64,
) -> RamComparison {
    let fp32_bytes = params.saturating_mul(4);
    let safe_bpp = if bytes_per_quant_param.is_finite() && bytes_per_quant_param > 0.0 {
        bytes_per_quant_param
    } else {
        0.0
    };

    let raw_weights = (params as f64 * safe_bpp).ceil();
    let weight_bytes = if !raw_weights.is_finite() || raw_weights <= 0.0 {
        0
    } else if raw_weights >= u64::MAX as f64 {
        u64::MAX
    } else {
        raw_weights as u64
    };

    let quantized_bytes = weight_bytes.saturating_add(kv_overhead_bytes);
    let effective_ratio = if quantized_bytes == 0 || fp32_bytes == 0 {
        0.0
    } else {
        fp32_bytes as f64 / quantized_bytes as f64
    };
    let within_10x_target = quantized_bytes > 0 && effective_ratio >= 10.0;

    RamComparison {
        params,
        fp32_bytes,
        quantized_bytes,
        effective_ratio,
        within_10x_target,
    }
}
