# Compute Kernel Optimization Targets (`runtime/opt/`)

Prioritizes high-impact, hardware-aware kernel optimizations while enforcing strict numerical accuracy verification against the unquantized reference path.

---

## 1. Optimization Priority Order

1. **Quantized Dot-Product Fusion (Highest Impact)**
   - Fuse dequantization directly inside the inner `q8_0` / `q4_0` dot-product loop (avoid materializing full `f32` weight matrices in RAM).
   - Accumulate integer products in `i32` per 32-element block before applying the floating-point block scale once per block—reduces memory bandwidth pressure by ~3.5× (`q8_0`) to ~7× (`q4_0`).
2. **CPU SIMD Backends**
   - **ARM64 (`NEON` / `dotprod`):** Primary target for Android `arm64-v8a`, iOS, and Apple Silicon. Use `SDOT` (`vdotq_s32`) for `q8_0`×`q8_0` blocks when `asimddp` is detected at runtime.
   - **x86_64 (`AVX2` + `FMA`):** Primary target for Linux/Windows/Intel macOS desktops. Use 256-bit integer multiply-add (`_mm256_maddubs_epi16` / `_mm256_madd_epi16`) with scalar fallback when CPUID lacks AVX2.
   - **Scalar Portable Fallback:** Always keep the zero-`unsafe` reference loop in `ai/kernels/src/quant_stub.rs` for Wasm, `armeabi-v7a`, `x86`, and correctness testing.
3. **GPU Compute Shaders (`WGSL` / Vulkan)**
   - Target `WGSL` (WebGPU) for browser/cross-platform desktop shaders and Vulkan compute for Android devices with Vulkan 1.1+.
   - Store packed 4-bit/8-bit weights in storage buffers, read coalesced 32-weight tiles into workgroup shared memory, and keep reduction accumulators in `f32`.

---

## 2. Numerical Accuracy & Regression Gate

Every optimized kernel MUST pass the offline reference test before replacing the scalar path:

1. **Unit-level dot-product tolerance:**
   - `f32` SIMD vs scalar: `max_abs_err <= 1e-4`.
   - `q8_0` SIMD vs `q8_0` scalar: exact integer accumulator match (`max_abs_err <= 1e-5` on final scaled float).
   - `q8_0` / `q4_0` vs `f32` reference: record RMSE and cosine similarity per layer.
2. **Model-level perplexity drift:**
   - Evaluate against a fixed, SHA-256-pinned offline corpus.
   - Record `perplexity_delta` inside `bench/profiles/baseline_contract.json`.
3. **No silent NaN/Inf propagation:**
   - Sanitize or trap non-finite outputs explicitly during validation tests.
4. **Throughput verification:**
   - Measure `cold_start_ms`, `peak_rss_kb`, and `tokens_per_sec` after 1 warmup + 5 timed runs on identical hardware before claiming speedups.
