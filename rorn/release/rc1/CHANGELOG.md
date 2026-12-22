# Rorn Changelog

All notable changes across the self-contained `rorn/` repository leading up to `v1.0.0-rc1`.

## [1.0.0-rc1] — Phase 10 (Release Candidate & Ecosystem Freeze)

- Added consolidated architecture and offline developer guides: `docs/ARCHITECTURE.md` and `docs/QUICKSTART.md`.
- Added release candidate governance artifacts under `release/rc1/`: `SECURITY_AUDIT.md`, `CHANGELOG.md`, and `rc1_manifest.json`.
- Extended `scripts/build_phase.sh` in place with `run_phase_10()` (`--phase 10` and updated `--all` spanning Phases 1–10).
- Extended `.github/workflows/rorn-ci.yml` in place with the `phase10-rc-gate` job validating `rc1_manifest.json` and guarding against leftover legacy `phase*.yml` workflows or `build_phase[0-9]*.sh` scripts.
- Updated `release/RELEASE_CHECKLIST.md` and `README.md` with `v1.0.0-rc1` sign-off items and documentation links.
- No new `phase10.yml` or `build_phase10.sh` files were introduced.

## Phase 9 — End-to-End Verification & Unified Build Runner

- Consolidated per-phase build runners (`build_phase1.sh`–`build_phase8.sh`) into `scripts/build_phase.sh`.
- Added `tests/e2e/smoke_matrix.txt`, `tests/e2e/run_e2e.sh`, and `release/verify/artifact_audit.md`.

## Phase 8 — Native Kernels, Multi-ABI Matrix & Unified CI

- Consolidated per-phase GitHub Actions workflows (`phase1.yml`–`phase7.yml`) into `.github/workflows/rorn-ci.yml`.
- Added tiered kernel roadmap (`ai/kernels_native/README.md`, `simd_plan.md`, `verify_kernels.sh`).
- Added declarative cross-platform matrix `release/matrix/targets_matrix.json` covering 4 Android ABIs, Linux, macOS, Windows, and Wasm.

## Phase 7 — Self-Hosting, Tooling DX & Continuous AI Loop

- Added stage-1 self-hosting smoke check (`selfhost/stage1_check.ror`, `bootstrap_verify.sh`).
- Added formatter/LSP contracts (`tooling/fmt_lsp/format_contract.md`, `diagnostics_schema.json`).
- Added continuous append-only AI growth loop docs and checks (`ai/loop/append_cycle.md`, `verify_growth.sh`).

## Phase 6 — Standard Libraries, Verification & Release Hardening

- Added stdlib layout (`stdlib/README.md`, `io.ror`, `net.ror`, `tensor.ror`, `ffi.ror`).
- Added adversarial `.ror`/`.rir` fuzz-like tests (`tests/fuzz_like_inputs.rs`) and C-ABI parity checker (`tests/verify_abi.sh`).
- Added `release/RELEASE_CHECKLIST.md`, `release/versioning.md`, and reproducible packager `release/package_release.sh`.

## Phase 5 — Memory & Throughput Optimization

- Added offline size and memory budget harness (`bench/harness/`) and honest measurement contract (`bench/profiles/baseline_contract.json`).
- Added slab allocator and kernel target specifications (`runtime/opt/`).

## Phase 4 — Growable AI Engine

- Added `.rshard` v1 protocol (`RSHD` 28-byte header + IEEE CRC-32) and atomic `manifest.json` registry (`ai/growable_graph/`).
- Added safe read-only `ShardReader` (`ai/mmap_loader/`) and quantization stubs for `f32`, `q8_0`, and `q4_0` (`ai/kernels/`).

## Phase 3 — Multi-Platform Targets & Packaging

- Added minimal arena runtime (`runtime/core/`) and Android JNI panic-safe entry (`runtime/targets/android/jni_entry.rs`).
- Documented multi-ABI Android (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), iOS XCFramework, desktop, and Wasm packaging plans.

## Phase 2 — Universal Interop Bridge

- Added stable C-ABI v1 (`bridge/c_abi/rorn_abi.h`, `RORN_ABI_VERSION = 1`), panic-contained Rust shim (`runtime_shim.rs`), and `RornBuf` ownership contract.
- Added Wasm/WIT spec (`bridge/wasm_wit/rorn.wit`) and host wrappers for Python (`ctypes`), JS/Wasm, Kotlin/JNI, and Swift/iOS.

## Phase 1 — Core Compiler (`rorc`) & Compact IR (`.rir`)

- Created zero-dependency Rust workspace (`compiler/`, `tooling/rorc/`).
- Implemented lexer, AST, parser, LEB128/ZigZag `.rir` encoder/decoder with deduplicated symbol table and `--strip`, and portable C11 emitter.
- Verified `examples/hello.ror` (`58 B` source → `42 B` `.rir` / `38 B` stripped / `114 B` C11).

## Phase 0 — Specification & Ecosystem Freeze

- Froze initial repository contract (`PHASE0_FREEZE.md`), grammar/IR specs (`spec/`), JSON schemas (`schemas/`), and `scripts/freeze_check.sh`.
