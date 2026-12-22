# Block-Quantized SIMD & Fallback Plan (`simd_plan.md`)

Defines memory layout, alignment, accumulation, and fallback contracts for accelerated `q8_0` and `q4_0` dot-product kernels matching `ai/kernels/src/quant_stub.rs`.

## 1. Frozen Block Layouts

| Format | Block Size | Scale | Packed Weights | Total Bytes |
| --- | --- | --- | --- | --- |
| `q8_0` | 32 weights | `f32` (4 bytes) | 32 × `i8` (32 bytes) | **36 bytes** |
| `q4_0` | 32 weights | `f16` (2 bytes) | 32 × 4-bit nibbles (16 bytes) | **18 bytes** |

Non-finite `f32` inputs (`NaN`, `+inf`, `-inf`) MUST be sanitized to `0.0` during quantization (`quantize_block_i8`).

## 2. Dot-Product Execution Rules

### `q8_0` Dot Product (`dot_q8_0(a, b)`)
- Compute `acc: i32 = sum_{i=0..31} (a.values[i] as i32) * (b.values[i] as i32)`.
- Maximum per-block magnitude: `32 * 127 * 127 = 516,128`, well inside signed `i32` (no overflow risk per block; up to `4,160` full-scale blocks before `i32` saturation, so multi-block reductions MUST accumulate scaled `f32`/`f64` partials per block).
- Scale result as `(acc as f32) * a.scale * b.scale`; sanitize non-finite result to `0.0`.

### `q4_0` Unpack & Dot Product
- Extract low nibble `(byte & 0x0F)` and high nibble `((byte >> 4) & 0x0F)`, re-center by `-8`, accumulate in `i32`, and multiply by decoded `f16` scales.

## 3. Alignment & Memory Access Requirements

- **Packed `.rshard` payload:** On disk, blocks are tightly packed (36 B for `q8_0`, 18 B for `q4_0`), which is **not** 32-byte aligned across consecutive blocks.
- **Unaligned loads required:** SIMD kernels MUST use unaligned vector load intrinsics (`vld1q_s8` on `NEON`, `_mm256_loadu_si256` on `AVX2`) or copy into a 32-byte-aligned scratch buffer in `runtime/core/src/arena.rs`. Never cast arbitrary `.rshard` byte offsets directly to aligned `&[__m256i]` references.
- **SoA optional fast path:** Hot resident shards copied into RAM may split scales and `i8` weight planes into 16/32-byte aligned arrays for aligned vector loads without altering on-disk `.rshard` format.

## 4. Target Dispatch & Safe Fallback Matrix

| Target / Condition | Selected Kernel | Guard |
| --- | --- | --- |
| `aarch64` with `neon` | ARM `NEON` `i8` widen-multiply-add (`vmull_s8` / `vpaddlq`) | `#[cfg(target_arch = "aarch64")]` + runtime feature check |
| `x86_64` with `avx2` | `AVX2` `i8 -> i16 -> i32` (`_mm256_madd_epi16`) | `#[cfg(target_arch = "x86_64")]` + `std::is_x86_feature_detected!("avx2")` |
| `armv7`, `i686`, `wasm32`, missing ISA, or `force_fallback` | Scalar Tier 0 (`quant_stub::dequantize_dot_approx`) | Unconditional zero-`unsafe` default |
| GPU init error (`WGSL`/Vulkan) | Scalar or SIMD CPU tier | `runtime/core/src/fallback.rs` |
