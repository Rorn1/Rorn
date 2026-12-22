pub mod mem_budget;
pub mod size_report;

#[cfg(test)]
mod tests {
    use super::mem_budget::estimate_ram_ratio;
    use super::size_report::measure_source;
    use rorn_ai::kernels::quant_stub::estimate_ram;
    use rorn_runtime::runtime_version;

    const HELLO_ROR: &str = include_str!("../../../examples/hello.ror");

    #[test]
    fn size_report_measures_hello_ror_ratios() {
        assert_eq!(runtime_version(), 1);

        let default_m = measure_source(HELLO_ROR, false).expect("default measurement failed");
        let stripped_m = measure_source(HELLO_ROR, true).expect("stripped measurement failed");

        assert!(default_m.ror_bytes > 0);
        assert!(default_m.rir_bytes > 0);
        assert!(default_m.c_bytes > 0);
        assert!(default_m.ratio_rir_to_ror > 0.0);
        assert!(default_m.ratio_rir_to_ror < 1.0);
        assert!(stripped_m.rir_bytes < default_m.rir_bytes);

        println!(
            "[size_report] .ror={} B | .rir={} B (ratio {:.3}) | .rir(stripped)={} B | out.c={} B",
            default_m.ror_bytes,
            default_m.rir_bytes,
            default_m.ratio_rir_to_ror,
            stripped_m.rir_bytes,
            default_m.c_bytes
        );
    }

    #[test]
    fn mem_budget_flags_10x_target_honestly() {
        // q8_0 (~1.125 B/param) is ~3.5x smaller than fp32 -> does NOT hit 10x target.
        let q8 = estimate_ram_ratio(1_000_000, 1.125, 64 * 1024);
        assert!(q8.effective_ratio > 3.0 && q8.effective_ratio < 4.0);
        assert!(!q8.within_10x_target);

        // q4_0 (~0.5625 B/param) is ~7.1x without KV -> still honestly below 10x.
        let q4 = estimate_ram_ratio(1_000_000, 0.5625, 0);
        assert!(q4.effective_ratio > 7.0 && q4.effective_ratio < 7.2);
        assert!(!q4.within_10x_target);

        // 2-bit-class weights (~0.325 B/param) with small KV can meet >=10x target.
        let q2_tight = estimate_ram_ratio(10_000_000, 0.325, 1024 * 1024);
        assert!(q2_tight.effective_ratio >= 10.0);
        assert!(q2_tight.within_10x_target);

        // Same weights with large KV cache drop below 10x -> flagged false.
        let q2_kv_heavy = estimate_ram_ratio(10_000_000, 0.325, 4 * 1024 * 1024);
        assert!(q2_kv_heavy.effective_ratio < 10.0);
        assert!(!q2_kv_heavy.within_10x_target);

        // Cross-check against rorn_ai quant_stub estimator.
        let ai_est = estimate_ram(1_024);
        assert!(ai_est.q8_0_bytes < ai_est.f32_bytes);

        // Degenerate / NaN inputs remain finite and safe.
        let zero = estimate_ram_ratio(0, f64::NAN, 0);
        assert_eq!(zero.effective_ratio, 0.0);
        assert!(!zero.within_10x_target);
    }
}
