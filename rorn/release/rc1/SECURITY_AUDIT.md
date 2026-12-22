# Rorn `v1.0.0-rc1` Security & Reliability Audit

Audit scope: `rorn/` workspace covering Phases 0 through 10 (`v1.0.0-rc1` release candidate). All findings below are grounded in static inspection of the current repository files on disk.

## 1. C-ABI & FFI Memory-Safety Boundary (`bridge/c_abi/`)

| Check | Status | Evidence & Notes |
|---|---|---|
| Null-pointer validation on `src` | PASS | `runtime_shim.rs::read_utf8_src` rejects `src.is_null()` with `RornStatus::ErrNull`. |
| Length overflow guard (`isize::MAX`) | PASS | `read_utf8_src` rejects `len > isize::MAX as usize` before calling `slice::from_raw_parts`. |
| Null-pointer validation on `out_buf` | PASS | `compile_to_rir_safe` and `emit_c_safe` check `out_buf.is_null()` before entering `catch_unwind` and initialize `*out_buf = RornBuf::empty()`. |
| UTF-8 validation of foreign input | PASS | `str::from_utf8(bytes)` maps invalid UTF-8 to `RornStatus::ErrLex` with no UB. |
| Empty buffer free safety | PASS | `RornBuf::free` checks `!self.ptr.is_null() && self.cap > 0`; `free_empty_buf_is_safe` unit test exists. |
| C99 header contract & parity | PASS | `rorn_abi.h` defines `RORN_ABI_VERSION 1u` matching `bridge/c_abi/src/lib.rs` across all 5 exported symbols; `tests/verify_abi.sh` verifies parity. |
| Double-free / forged `RornBuf` caveat | DOCUMENTED | `rorn_free_buf` trusts callers to pass an unmodified `RornBuf` allocated by `librorn_bridge` exactly once. All host wrappers document this contract. |

## 2. Panic Containment Across FFI & JNI Boundaries

| Check | Status | Evidence & Notes |
|---|---|---|
| `rorn_check_src` | PASS | Wrapped in `catch_unwind(AssertUnwindSafe(...))`, returning `RornStatus::ErrInternal` on panic. |
| `rorn_compile_to_rir` | PASS | Wrapped in `catch_unwind`; `*out_buf` reset to empty before parsing so callers never receive uninitialized pointers on error. |
| `rorn_emit_c` | PASS | Wrapped in `catch_unwind` with empty buffer pre-initialization. |
| `rorn_free_buf` | PASS | Wrapped in `catch_unwind` to prevent unwinding across C frames. |
| Android JNI entry (`jni_entry.rs`) | PASS | `Java_com_rorn_runtime_RornNative_runtimeVersion` wraps execution in `catch_unwind`, returning `-1` instead of unwinding into ART/JVM. |
| Release ELF unwind tables | REQUIRED | When stripping release `.so` artifacts, keep unwind tables intact so `catch_unwind` stays functional (`release/verify/artifact_audit.md`). |

## 3. `.rir` Binary IR Hardening (`compiler/src/ir.rs`)

| Check | Status | Evidence & Notes |
|---|---|---|
| Minimum header length check | PASS | `decode_header_and_symbols` rejects buffers `< 8` bytes with `IrError::UnexpectedEof`. |
| Magic byte validation | PASS | Rejects non-`RORI` (`[0x52, 0x4F, 0x52, 0x49]`) inputs with `IrError::InvalidMagic`. |
| Version validation | PASS | Rejects any `u16` version other than `IR_VERSION` (`1`) with `IrError::UnsupportedVersion`. |
| LEB128 varint overflow guard | PASS | `decode_varint` rejects 10th-byte values `> 1` at `shift == 63` and `shift > 63` with `IrError::VarintOverflow`. |
| Truncated varint / EOF guard | PASS | Checked before every byte read (`UnexpectedEof("truncated varint")`). |
| Symbol length overflow & bounds | PASS | Uses `usize::try_from(len_u64)` and `offset.checked_add(len)` plus `end > bytes.len()` before slicing. |
| UTF-8 symbol entry check | PASS | `std::str::from_utf8` returns `IrError::InvalidUtf8` on malformed byte sequences. |
| Adversarial fuzz-like coverage | PASS | `tests/fuzz_like_inputs.rs` covers short headers, bad magic/version, 10/11-byte varint overflows, huge symbol count/length, and invalid UTF-8. |
| Deep AST recursion limit | TRACKED | `Parser` uses direct recursion without an explicit `MAX_PARSE_DEPTH` constant yet; `tests/fuzz_like_inputs.rs` tests bounded depth (`64`). Track adding an explicit depth cap in post-RC1 hardening. |

## 4. `.rshard` Growable AI Shard Validation (`ai/mmap_loader/src/shard_reader.rs`)

| Check | Status | Evidence & Notes |
|---|---|---|
| Minimum header length (28 B) | PASS | Rejects buffers `< 28` bytes (`SHARD_HEADER_SIZE`). |
| Magic & format version | PASS | Enforces `RSHD` (`[0x52, 0x53, 0x48, 0x44]`) and `SHARD_VERSION == 1`. |
| Quantization tag allowlist | PASS | `QuantTag::from_u8` accepts only `{1 (f32), 2 (q8_0), 3 (q4_0)}`. |
| Payload bounds & overflow math | PASS | Uses `usize::try_from(payload_len)` and `checked_add` before checking `payload_end > bytes.len()`. |
| Integrity checksum | PASS | IEEE CRC-32 (`0xEDB88320`) verified when `FLAG_CRC32_ENABLED` (`0x01`) is set. |
| Safe payload slicing | PASS | `read_payload_slice` uses checked arithmetic and `bytes.get(abs_start..abs_end)`. |
| Zero-`unsafe` default loader | PASS | `ShardReader::open_readonly` uses safe buffered fallback (`UnixBufferedFallback` / `WindowsBufferedFallback` / `PortableBufferedFallback`) until raw `mmap` is opted in. |

## 5. Supply-Chain & Offline Hygiene

| Check | Status | Evidence & Notes |
|---|---|---|
| Zero third-party Cargo crates | PASS | Workspace members (`compiler`, `tooling/rorc`, `bridge`, `runtime`, `ai`, `bench`) use Rust `std`/`core` and local path dependencies only. |
| Zero `.env` secrets / API keys | PASS | No secret files, tokens, or credentials exist inside `rorn/`. |
| Zero runtime network downloads | PASS | Compiler, bridge, runtime, shard loader, and verification scripts operate strictly offline. |
| Reproducible archive pipeline | PASS | `release/package_release.sh` normalizes GNU `tar` metadata (`--sort=name`, `--mtime="UTC 1970-01-01"`, `--owner=0`, `--group=0`) and compresses with `gzip -n -9`. |

## 6. Open Pre-Tag Findings (Must Resolve Before Final `v1.0.0` GA)

1. **Empty `.ror` source files on disk (release blocker for `v1.0.0` E2E gate):** Five `.ror` files are currently `0` bytes and cause `tests/e2e/run_e2e.sh` to fail as designed:
   - `examples/tiny_growable_ai.ror`
   - `stdlib/io.ror`
   - `stdlib/net.ror`
   - `stdlib/tensor.ror`
   - `stdlib/ffi.ror`
2. **Legacy runner file present on disk:** `scripts/build_phase8.sh` still exists alongside the unified `scripts/build_phase.sh`, which causes `build_phase.sh --phase 9` and the CI leftover-script guard to fail until removed.
3. **Host Rust toolchain absent in isolated container:** `cargo` and `rustc` are not installed on this audit host, so `cargo test --workspace --offline` and native `rorc` compilation checks must execute in GitHub Actions (`.github/workflows/rorn-ci.yml`) or on a release workstation with Rust installed before cutting `v1.0.0`.
4. **Parser recursion guard:** Add an explicit `MAX_PARSE_DEPTH` constant to `compiler/src/parser.rs` to harden against untrusted deeply nested `.ror` inputs on small-stack mobile threads.
5. **Stale Phase 3 helper script:** `tooling/packager/manifest_check.sh` still references removed `phase3.yml` / `build_phase3.sh`; align it with `rorn-ci.yml` and `scripts/build_phase.sh` prior to GA packaging.
