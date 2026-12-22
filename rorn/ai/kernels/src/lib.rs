pub mod quant_stub;

#[cfg(test)]
mod tests {
    use super::quant_stub::{dequantize_dot_approx, estimate_ram, quantize_block_i8};

    #[test]
    fn quantize_dot_stays_finite_and_accurate() {
        let a: Vec<f32> = (0..32).map(|i| (i as f32 - 16.0) * 0.1).collect();
        let b: Vec<f32> = (0..32).map(|i| (i as f32) * 0.05).collect();
        let exact: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();

        let qa = quantize_block_i8(&a);
        let qb = quantize_block_i8(&b);
        let approx = dequantize_dot_approx(&qa, &qb);

        assert!(approx.is_finite());
        assert!((approx - exact).abs() < 0.25);

        // NaN/inf inputs must sanitize cleanly to finite outputs.
        let dirty = [f32::NAN, f32::INFINITY, 1.0, -1.0];
        let qd = quantize_block_i8(&dirty);
        assert!(dequantize_dot_approx(&qd, &qd).is_finite());
    }

    #[test]
    fn quantized_ram_footprint_shrinks_significantly() {
        let est = estimate_ram(1_024);
        assert_eq!(est.f32_bytes, 4_096);
        assert_eq!(est.q8_0_bytes, 1_152);
        assert_eq!(est.q4_0_bytes, 576);
        assert!(est.q4_0_bytes < est.q8_0_bytes);
        assert!(est.q8_0_bytes < est.f32_bytes);
    }
}
