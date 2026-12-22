# Rorn Native & Accelerated Kernels (`ai/kernels_native/`)

This directory specifies the tiered compute backend architecture for Rorn's growable `.rshard` engine. Every backend accelerates the same block-quantized mathematical contracts defined in `ai/kernels/src/quant_stub.rs` with zero third-party crate dependencies.

## Backend Hierarchy

| Tier | Backend | Target Platforms | Status |
| --- | --- | --- | --- |
| Tier 0 | Scalar Reference (Rust `std`/`core`) | All platforms (guaranteed fallback) | Implemented (`ai/kernels/src/quant_stub.rs`) |
| Tier 1 | ARM `NEON` SIMD (`i8` dot / widen) | Android `arm64-v8a`, iOS, Apple Silicon | Specified (`simd_plan.md`) |
| Tier 1 | x86_64 `AVX2` SIMD (`256-bit` lanes) | Linux, Windows, macOS x86_64 | Specified (`simd_plan.md`) |
| Tier 2 | `WGSL` / Vulkan Compute Shaders | Desktop GPUs, WebGPU, Android Vulkan | Planned after scalar & SIMD parity |

## Numerical Equivalence Policy

1. **Scalar reference is ground truth:** `quant_stub::dequantize_dot_approx` defines the canonical `q8_0` block dot-product output (`i32` integer accumulation scaled by `a.scale * b.scale`, non-finite outputs sanitized to `0.0`).
2. **Exact integer accumulation on SIMD:** `NEON` and `AVX2` integer dot-product kernels MUST preserve exact `i32` accumulation parity with Tier 0 for identical `Q8Block` inputs (`diff == 0` in the `i32` accumulator).
3. **Float tolerance on GPU compute:** `WGSL`/Vulkan FP32 or FP16 reductions MUST document max absolute and relative error against Tier 0 on deterministic synthetic fixtures before activation.
4. **Automatic safe fallback:** When CPU feature detection reports missing `NEON`/`AVX2` intrinsics or GPU initialization fails, execution routes to Tier 0 scalar kernels per `runtime/core/src/fallback.rs`.
5. **No silent precision drift:** Changing quantization layout (`f32` = tag `1`, `q8_0` = tag `2`, `q4_0` = tag `3`) requires an explicit `SHARD_VERSION` or quant-tag update in `ai/spec/shard_protocol.md`.
