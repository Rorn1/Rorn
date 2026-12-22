# Rorn Multi-ABI Target Matrix Guard (Phase 14)

Defines governance rules for maintaining `release/matrix/targets_matrix.json`, universal Android ABI support, and `bridge/c_abi/rorn_abi.h` v1 compatibility.

## 1. Protected Universal Android ABIs

All four Android ABIs are mandatory members of the Rorn `1.0.x` matrix and MUST NOT be dropped without a major version bump (`v2.0.0`):

| Android ABI | Rust Target Triple | Required ELF Page Alignment |
|---|---|---|
| `arm64-v8a` | `aarch64-linux-android` | `16384` bytes (`-Wl,-z,max-page-size=16384`) |
| `armeabi-v7a` | `armv7-linux-androideabi` | `4096` bytes |
| `x86` | `i686-linux-android` | `4096` bytes |
| `x86_64` | `x86_64-linux-android` | `16384` bytes (`-Wl,-z,max-page-size=16384`) |

Desktop (`x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`) and WebAssembly (`wasm32-unknown-unknown`) targets are likewise tracked in `tests/abi_smoke/expected_abis.txt`.

## 2. Rules for Adding or Removing Target ABIs

### Adding a New Target

1. Add the target object to `release/matrix/targets_matrix.json` with accurate `platform`, `rust_triple`, `artifact_name`, `page_alignment_bytes`, `strip_symbols`, and `simd_tier`.
2. Add the ABI or triple to `tests/abi_smoke/expected_abis.txt` only when CI and packaging docs support it.
3. Confirm the target compiles cleanly against the unmodified five-symbol C-ABI (`rorn_abi_version`, `rorn_check_src`, `rorn_compile_to_rir`, `rorn_emit_c`, `rorn_free_buf`) with `RORN_ABI_VERSION == 1u`.
4. Verify unwind tables remain intact when stripping release binaries so `catch_unwind` keeps containing panics across C/JNI boundaries.

### Removing or Deprecating a Target

1. Never silently remove any ABI listed in `tests/abi_smoke/expected_abis.txt` on the `1.0.x` LTS branch.
2. Mark deprecations in release notes at least one minor release ahead; physical removal requires a major version bump and synchronized updates to `targets_matrix.json`, `expected_abis.txt`, and `runtime/targets/`.

## 3. Graceful Fallback Policy (Native Bridge / SIMD Unavailable)

When a target host lacks a native shared library, optional cross-toolchain, or SIMD backend:

- **Compiler / build hosts:** `tests/abi_smoke/run_abi_smoke.sh` skips missing `rustup` targets cleanly rather than failing air-gapped containers; matrix integrity and `rorn_abi.h` symbol checks still run unconditionally.
- **Runtime SIMD kernels:** Dispatch falls back deterministically to the scalar Rust baseline (`ai/kernels/src/quant_stub.rs`) whenever `NEON`, `AVX2`, or GPU kernels are absent or unsupported.
- **Shard memory loading:** `ai/mmap_loader/src/shard_reader.rs` keeps a safe zero-`unsafe` read-only buffered fallback (`UnixBufferedFallback` / `WindowsBufferedFallback` / `PortableBufferedFallback`) if OS `mmap` is unavailable.
- **FFI / JNI errors:** Foreign calls return explicit status codes (`RORN_ERR_NULL`..`RORN_ERR_INTERNAL`, or `-1` on JNI) via `catch_unwind` instead of unwinding or crashing the host process.
