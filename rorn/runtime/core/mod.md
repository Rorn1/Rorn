# Rorn Core Runtime Design

The `rorn_runtime` core module is a minimal, zero-dependency execution foundation intended for embedding inside mobile, desktop, and WebAssembly binaries without dragging in large allocators or network stacks.

## 1. Arena Allocation (`core/src/arena.rs`)
- Provides a fixed-capacity, zero-`unsafe` bump allocator (`Arena`) backed by a single contiguous `Vec<u8>`.
- Supports arbitrary power-of-two alignments (e.g., 1, 4, 8, 16, 64 bytes for SIMD buffers) with checked arithmetic against integer overflow.
- Returns byte offsets rather than long-lived references so callers never violate borrow rules or hold dangling pointers.
- `reset()` rewinds the cursor to `0` in `O(1)` time without freeing or reallocating backing memory—ideal for per-request or per-token scratch frames.

## 2. Deterministic Cleanup
- All runtime buffers are owned inside explicit structs (`Arena`, `RornBuf`) with deterministic drop semantics.
- No global mutable heap state or background threads are spawned by `rorn_runtime`.
- Dropping the arena releases all scratch memory in one allocator call.

## 3. Size & Symbol Stripping
- Build release artifacts with minimal footprint:
  ```bash
  RUSTFLAGS="-C opt-level=z -C panic=abort" cargo build --offline --manifest-path runtime/Cargo.toml --release
  ```
- Note: When building `cdylib` targets that wrap calls in `std::panic::catch_unwind` (such as JNI entrypoints), use `panic = "unwind"` so trap interception remains active.
- Strip debug symbols after linking using the platform tool (`strip`, `llvm-strip`, or `xcrun strip -x`) and inspect sizes with `tooling/packager/manifest_check.sh`.

## 4. Fallback Policy (`core/src/fallback.rs`)
- `ExecutionMode` governs how the runtime degrades if a primary compact path is unavailable on a host device:
  - `PrimaryCompact`: default compact `.rir` execution path; may degrade gracefully if unsupported features appear.
  - `NativeFallbackForced`: explicitly forces the native platform bridge/host path (useful for debugging or incompatible CPUs).
  - `StrictPrimaryOnly`: forbids silent fallback; returns an explicit error instead of degrading.
- Precedence rule: `strict = true` always wins over `force_fallback = true` so fail-fast deployments cannot accidentally bypass strict checks.
