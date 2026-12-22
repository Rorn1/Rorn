# Rorn `v1.0.0` GA Release Notes

Rorn `v1.0.0` (General Availability) freezes the Phase 0–11 self-contained language ecosystem strictly inside `rorn/`, built with zero third-party crate dependencies (`std`/`core` only), zero cloud APIs, zero `.env` requirements, and zero runtime downloads.

## Highlights

- **Compact `.ror` syntax & `rorc` compiler:** Ultra-short keywords (`f`, `v`, `r`) and types (`i`, `f64`, `s`, `b`, `t`) compiled through a zero-dependency lexer, AST, recursive-descent parser, and standalone C11 emitter (`<stdio.h>` only).
- **Compact `.rir` binary IR (v1):** Fixed 8-byte `RORI` header (`flags`: `0` default, `1` stripped), unsigned LEB128 varints with ZigZag encoding for signed `i64` literals, slot-indexed locals, and deduplicated UTF-8 symbol table. Reference `examples/hello.ror`: `58 B` source → `42 B` `.rir` / `38 B` stripped / `114 B` C11.
- **Universal C-ABI / Wasm / JNI bridge (`RORN_ABI_VERSION == 1`):** Five-symbol stable C-ABI (`rorn_abi_version`, `rorn_check_src`, `rorn_compile_to_rir`, `rorn_emit_c`, `rorn_free_buf`) with `catch_unwind` panic containment across Rust/C/JNI boundaries, Wasm/WIT spec (`bridge/wasm_wit/rorn.wit`), and host wrappers for Python (`ctypes`), JavaScript/Wasm, Kotlin/JNI, and Swift/iOS.
- **Android multi-ABI & cross-platform matrix:** Declarative targets in `release/matrix/targets_matrix.json` covering Android (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`, with `16 KB` ELF page alignment on `arm64-v8a`/`x86_64`), Linux, macOS, Windows, and `wasm32-unknown-unknown`.
- **Growable `.rshard` AI engine (v1):** Models have no pre-locked parameter count; training appends immutable `.rshard` segments (`RSHD` 28-byte header + IEEE CRC-32 `0xEDB88320`) with atomic `manifest.json` updates and read-only `ShardReader` supporting `f32` (`128 B/32`), `q8_0` (`36 B/32`), and `q4_0` (`18 B/32`).
- **Offline package registry (`registry_local/`):** Air-gapped `index.json` pinning `rorn_compiler`, `rorn_bridge`, `rorn_runtime`, `rorn_ai`, and `stdlib` at `"1.0.0"` (`"ga"`) with relative in-repo paths only.
- **Unified runner & CI:** One build/verification script (`scripts/build_phase.sh`, `--phase 1..11`, `--all`) and one consolidated GitHub Actions workflow (`.github/workflows/rorn-ci.yml`).

## Honest Engineering & Benchmark Rules

- **Source compactness ≠ automatic binary shrinkage:** Short `.ror` syntax reduces source and `.rir` bytes; final native executable size is governed by toolchain flags, libc linkage, and symbol stripping.
- **Growable shards ≠ automatic RAM reduction:** Physical memory savings require quantized weights (`q8_0`/`q4_0`), selective active-shard loading, and OS-paged `mmap` backing (default loader currently uses a safe zero-`unsafe` buffered fallback).
- **Apples-to-apples benchmarks only:** Unmeasured fields in `bench/profiles/baseline_contract.json` remain `null`. Publish metrics only with exact OS, CPU, RAM, Rust compiler version, cache warmup state, accuracy tolerance, and binary strip flags.

## Pre-Tag Field Verification Reminders

- Confirm the 5 `.ror` files listed in `release/rc1/SECURITY_AUDIT.md` (`examples/tiny_growable_ai.ror`, `stdlib/{io,net,tensor,ffi}.ror`) are populated and pass `tests/e2e/run_e2e.sh` before cutting the public `v1.0.0` tag.
- Confirm any leftover legacy `scripts/build_phase8.sh` is removed so `release/ga/verify_ga.sh` and `phase11-ga-gate` pass cleanly.
- Execute `cargo test --workspace --offline` on a release host or GitHub Actions runner with `cargo`/`rustc` installed.
- Package and verify the deterministic archive with SHA-256: `./release/package_release.sh --version 1.0.0 && sha256sum -c dist/rorn-1.0.0.tar.gz.sha256`.
