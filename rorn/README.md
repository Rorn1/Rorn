# Rorn (`.ror`) — Phase 1 Core Compiler & Compact IR

Rorn is a compact, local-first programming language with a zero-dependency Rust workspace (`std` only) compiling `.ror` source files into dense `.rir` binary IR and portable C99/C11 code.

## Compact Syntax

- Keywords: `f` (function), `v` (variable), `r` (return)
- Types: `i` (int64), `f64` (float64), `s` (string), `b` (bool), `t` (tensor)

```ror
f main() {
  v msg = "Hello Rorn";
  print(msg);
  r 0;
}
```

## Phase 1 Workspace

- `Cargo.toml` — workspace root (`compiler`, `tooling/rorc`, `resolver = "2"`)
- `compiler/` (`rorn_compiler`) — `lexer`, `ast`, `parser`, `ir` (LEB128 varints, slot-indexed locals, deduplicated symbol table), `codegen_c`
- `tooling/rorc/` (`rorc`) — CLI binary depending only on `rorn_compiler`
- `spec/` — frozen `grammar.ebnf` and `.rir` binary format spec (`ir-format.md`)
- `scripts/build_phase.sh` — unified offline verification and end-to-end build runner

## CLI Usage

```bash
# Lex and parse validation
rorc check examples/hello.ror

# Compile to compact binary IR (.rir) and print byte size comparison
rorc build examples/hello.ror -o target/hello.rir

# Strip variable names from symbol table (header flag = 1)
rorc build examples/hello.ror -o target/hello.stripped.rir --strip

# Transpile to portable C using <stdio.h> only
rorc emit-c examples/hello.ror -o target/out.c
```

## Offline Build & Test

Requires only a local Rust toolchain (`cargo` / `rustc`, 2021 edition). No internet access, third-party crates, or `.env` files are needed.

```bash
cd rorn
cargo test --offline -- --nocapture
chmod +x scripts/build_phase.sh
./scripts/build_phase.sh --phase 1
```

## Phase 8 & Consolidated CI

Phase 8 adds tiered native kernel specs (`ai/kernels_native/`), a declarative multi-ABI target matrix (`release/matrix/targets_matrix.json`), and consolidates all per-phase GitHub Actions workflows into **one** workflow:

- **Single CI workflow:** `.github/workflows/rorn-ci.yml` replaces `phase1.yml`–`phase7.yml` and runs `structure-and-specs`, `abi-and-contracts`, `offline-rust-tests`, and `phase8-release-gate`.
- **Policy for future phases:** Do **not** add new `phaseN.yml` files; append new jobs/steps to `.github/workflows/rorn-ci.yml` and update existing specs/checklists in place.
- **Local Phase 8 gate:**

```bash
chmod +x scripts/build_phase.sh ai/kernels_native/verify_kernels.sh
./scripts/build_phase.sh --phase 8
```

## Phase 9 & Unified Build Script

All per-phase runners are consolidated into **one** unified script: `scripts/build_phase.sh`.

```bash
chmod +x scripts/build_phase.sh tests/e2e/run_e2e.sh

# List all supported phases (1..35)
./scripts/build_phase.sh --list

# Run all phases + offline workspace tests (default)
./scripts/build_phase.sh --all

# Run a single phase or static checks only
./scripts/build_phase.sh --phase 20
./scripts/build_phase.sh --all --check-only

# Run E2E smoke matrix verification directly
./tests/e2e/run_e2e.sh
```

See `release/verify/artifact_audit.md` for reproducible archive, checksum, ABI symbol stability, and rollback criteria.

## Phase 33 — Type System, Generics, Traits & `Option`/`Result`

Phase 33 adds interned types, source-spanned name/type diagnostics, local inference and unification, generic bounds, trait implementation signature checks, deterministic generic specialization names, and built-in `Option<T>` / `Result<T, E>` types with `?` propagation checks. The compact `f`/`v`/`r` syntax remains supported.

```ror
f identity<T>(value: T): T { r value; }
f main(): i64 { r identity(7); }
```

Run the offline pass/fail compiler gate with:

```bash
./scripts/build_phase.sh --phase 33
```

The consolidated `tests/typecheck/verify_typecheck.sh` validates accepted/rejected `.ror` fixtures and runs `cargo test --offline -p rorn_compiler`; no phase-specific workflow or runner is added.

## Phase 34 — Control Flow, Closures & Pattern Matching

Phase 34 adds exhaustive enum/tuple/struct matching with guarded and OR patterns, `if let`, integer ranges, `while`/`loop`/`for`, labelled exits, typed `Option`/`Result` propagation, and lifted closures with deterministic capture environments. `Fn<Args..., Return>` supplies an expected closure signature. Closures borrow immutable locals by default; `move` captures values. Returning closures is rejected because this phase's C backend uses stack-lifetime environments.

Run the offline gate with:

```bash
./scripts/build_phase.sh --phase 34
```

The consolidated `tests/control_flow/verify_control_flow.sh` checks positive and negative diagnostics, `RORI` output, generated C execution where available, and offline compiler tests. Phase 34 is included in `--all`; it adds no phase-specific workflow or runner.

## Phase 35 — Modules, Visibility & Offline Registry

Phase 35 adds relative `mod` loading, explicit `use module::item` imports, `pub`/`pub(crate)` export checks, import-cycle diagnostics, deterministic linked `.rir` generation, and SHA-256-verified registry packages resolved only from the local registry index and lockfile. The CLI accepts `--lock <path>` and `rorc build <root.ror> --emit-rir <out.rir>`.

Run the offline module and registry gate with:

```bash
./scripts/build_phase.sh --phase 35
```

`registry_local/rorn.lock.json` pins package versions, relative source paths, and content hashes. Phase 35 is integrated into the existing unified runner and CI workflow; it does not add a per-phase script or workflow.

## Phase 36 — Memory, Ownership & Concurrency

Phase 36 adds source-spanned ownership diagnostics for moves and overlapping borrows, reverse-declaration cleanup plans, deterministic arena scopes, and zero-dependency bounded channels and joined task groups. Compiler built-ins `move_value`, `borrow`, `borrow_mut`, `drop`, `spawn`, `join`, `non_send`, `channel`, `send`, `recv`, `close`, and `arena_scope` expose the supported checks.

Run the offline gate with:

```bash
./scripts/build_phase.sh --phase 36
```

The consolidated `tests/borrowck/verify_borrowck.sh` checks positive and negative ownership/concurrency cases and runs offline compiler and runtime tests. Phase 36 is part of `--all` and the existing CI workflow; no phase-specific runner or workflow is added.

## Phase 37 — Standard Library Expansion & Tensor/Shard Ops

Phase 37 adds offline Rust runtime APIs for collections, UTF-8 strings, normalized paths and atomic file writes, deterministic JSON, monotonic time, and explicit-timeout loopback networking. Tensor helpers validate shape/stride bounds and read/write CRC-checked F32 and Q8_0 `.rshard` data. The `.ror` modules document compiler-supported contracts; host functionality is implemented in the std-backed Rust runtime.

Run the consolidated offline gate with:

```bash
./scripts/build_phase.sh --phase 37
```

The gate checks `.ror` fixtures and runs offline compiler, runtime, and AI tests. Phase 37 is included in `--all` and the existing CI workflows; no phase-specific script or workflow is added.

## Phase 38 — Tooling, Formatter, Diagnostics & LSP

Phase 38 adds deterministic comment-preserving `rorc fmt` / `ror fmt`, non-mutating `--check --diff`, schema-shaped JSON diagnostics, statement-level parser error recovery, and a stdio JSON-RPC LSP with initialize, document diagnostics, hover, definition, completion, and shutdown support. `rorc test <file.ror>` provides a compiler-check test target. All new tooling uses the existing compiler and Rust standard library only.

Run the offline gate with:

```bash
./scripts/build_phase.sh --phase 38
```

The gate checks formatter idempotency, LSP framing and capabilities, recovered multi-error diagnostics, and compiler/tooling unit tests. Phase 38 is included in `--all` and the existing CI workflow copies; no phase-specific workflow or runner is added.

## Phase 10 — Release Candidate `v1.0.0-rc1`

Rorn `v1.0.0-rc1` consolidates documentation, security hardening checks, and release-candidate verification inside the existing unified runner and CI workflow (no `phase10.yml` or `build_phase10.sh`).

- **Architecture:** [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- **Offline Quickstart:** [`docs/QUICKSTART.md`](docs/QUICKSTART.md)
- **Security Audit:** [`release/rc1/SECURITY_AUDIT.md`](release/rc1/SECURITY_AUDIT.md)
- **Changelog:** [`release/rc1/CHANGELOG.md`](release/rc1/CHANGELOG.md)
- **RC1 Manifest:** [`release/rc1/rc1_manifest.json`](release/rc1/rc1_manifest.json)
- **Release Gate:** `./scripts/build_phase.sh --phase 10` and `phase10-rc-gate` in `.github/workflows/rorn-ci.yml`

## Phase 11 — General Availability `v1.0.0` GA & Offline Registry

Rorn `v1.0.0` GA adds an air-gapped local package registry (`registry_local/`) and final GA verification inside the existing unified runner and CI workflow (no `phase11.yml` or `build_phase11.sh`).

- **GA Release Notes:** [`release/ga/NOTES.md`](release/ga/NOTES.md)
- **GA Manifest:** [`release/ga/ga_manifest.json`](release/ga/ga_manifest.json)
- **GA Verifier:** [`release/ga/verify_ga.sh`](release/ga/verify_ga.sh) (`./scripts/build_phase.sh --phase 11`)
- **Offline Registry:** [`registry_local/README.md`](registry_local/README.md) & [`registry_local/index.json`](registry_local/index.json) (pins `rorn_compiler`, `rorn_bridge`, `rorn_runtime`, `rorn_ai`, and `stdlib` at `1.0.0` `ga`)
- **CI Gate:** `phase11-ga-gate` in `.github/workflows/rorn-ci.yml`

## Phase 12 — `1.0.x` LTS Maintenance & ABI Compatibility Guards

The `1.0.x` LTS line guarantees backward compatibility across `.ror` syntax, `.rir` v1 (`RORI`), C-ABI v1 (`rorn_abi.h`), and `.rshard` v1 (`RSHD`) manifests, verified inside the existing unified runner and CI workflow (no `phase12.yml` or `build_phase12.sh`).

- **LTS Policy:** [`release/lts/LTS_POLICY.md`](release/lts/LTS_POLICY.md)
- **Backport Checklist:** [`release/lts/backport_checklist.md`](release/lts/backport_checklist.md)
- **C-ABI v1 Baseline:** [`tests/compat/abi_baseline_v1.txt`](tests/compat/abi_baseline_v1.txt)
- **Compat Guard:** [`tests/compat/check_lts_compat.sh`](tests/compat/check_lts_compat.sh) (`./scripts/build_phase.sh --phase 12`)
- **CI Gate:** `phase12-lts-compat` in `.github/workflows/rorn-ci.yml`

## Phase 13 — Telemetry-Free Offline Diagnostics & Checksum Hygiene

Phase 13 adds a zero-network, zero-PII diagnostic summary collector and cross-platform SHA-256 verification policy inside the unified runner and CI workflow (no `phase13.yml` or `build_phase13.sh`).

- **Diagnostics Guide:** [`tooling/diag/README.md`](tooling/diag/README.md)
- **Bundle Spec:** [`tooling/diag/bundle_spec.json`](tooling/diag/bundle_spec.json)
- **Collector Script:** [`tooling/diag/collect_offline_diag.sh`](tooling/diag/collect_offline_diag.sh) (`--dry-run` or write `dist/diag_summary.txt`)
- **Checksum Policy:** [`release/verify/phase13/checksum_policy.md`](release/verify/phase13/checksum_policy.md)
- **CI Gate:** `phase13-diag-verify` in `.github/workflows/rorn-ci.yml`

## Phase 14 — Multi-ABI Smoke Harness & Matrix Guard

Phase 14 validates universal Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), desktop targets, and `wasm32-unknown-unknown` against `targets_matrix.json` and `rorn_abi.h` v1 inside the unified runner and CI workflow (no `phase14.yml` or `build_phase14.sh`).

- **Expected ABIs:** [`tests/abi_smoke/expected_abis.txt`](tests/abi_smoke/expected_abis.txt)
- **Smoke Harness:** [`tests/abi_smoke/run_abi_smoke.sh`](tests/abi_smoke/run_abi_smoke.sh) (`./scripts/build_phase.sh --phase 14`)
- **Matrix Guard:** [`release/matrix/phase14/matrix_guard.md`](release/matrix/phase14/matrix_guard.md)
- **CI Gate:** `phase14-abi-smoke` in `.github/workflows/rorn-ci.yml`

## Phase 15 — Reproducible Archive Verification & Zero-Drift Gate

Phase 15 enforces deterministic packaging rules, top-level bundle hygiene, and stray-file checks inside the unified runner and CI workflow (no `phase15.yml` or `build_phase15.sh`).

- **Archive Policy:** [`release/archive_gate/policy.md`](release/archive_gate/policy.md)
- **Root Allowlist:** [`release/archive_gate/allowlist_roots.txt`](release/archive_gate/allowlist_roots.txt)
- **Gate Script:** [`tests/archive_diff/verify_archive_gate.sh`](tests/archive_diff/verify_archive_gate.sh) (`./scripts/build_phase.sh --phase 15`)
- **CI Gate:** `phase15-archive-gate` in `.github/workflows/rorn-ci.yml`

## Phase 16 — Offline Doc/Schema Drift & Link Integrity Gate

Phase 16 enforces canonical doc/schema presence, offline JSON syntax checks, relative link scanning, and stray-file hygiene inside the unified runner and CI workflow (no `phase16.yml` or `build_phase16.sh`).

- **Governance Policy:** [`docs/governance/doc_schema_policy.md`](docs/governance/doc_schema_policy.md)
- **Required Docs List:** [`tests/doc_drift/required_docs.txt`](tests/doc_drift/required_docs.txt)
- **Drift Check Script:** [`tests/doc_drift/check_doc_drift.sh`](tests/doc_drift/check_doc_drift.sh) (`./scripts/build_phase.sh --phase 16`)
- **CI Gate:** `phase16-doc-drift` in `.github/workflows/rorn-ci.yml`

## Phase 17 — Offline Provenance & Dependency Hygiene Gate

Phase 17 audits every `Cargo.toml` manifest inside `rorn/` for zero external/git/registry dependencies, rejects committed `.env` files, and checks script/workflow hygiene inside the unified runner and CI workflow (no `phase17.yml` or `build_phase17.sh`).

- **Provenance Policy:** [`release/provenance/policy.md`](release/provenance/policy.md)
- **Approved Manifests:** [`release/provenance/allowed_manifests.txt`](release/provenance/allowed_manifests.txt)
- **Hygiene Check Script:** [`tests/hygiene/check_hygiene.sh`](tests/hygiene/check_hygiene.sh) (`./scripts/build_phase.sh --phase 17`)
- **CI Gate:** `phase17-hygiene-gate` in `.github/workflows/rorn-ci.yml`

## Phase 18 — Shard-Manifest Round-Trip & Zero-Corruption Guard

Phase 18 defines atomic `.rshard` / `manifest.json` commit and rollback guarantees and verifies shard-manifest round-trip invariants inside the unified runner and CI workflow (no `phase18.yml` or `build_phase18.sh`).

- **Recovery Policy:** [`ai/recovery/recovery_policy.md`](ai/recovery/recovery_policy.md)
- **Round-Trip Fixture:** [`tests/shard_roundtrip/sample_manifest.json`](tests/shard_roundtrip/sample_manifest.json)
- **Verification Script:** [`tests/shard_roundtrip/verify_shard_roundtrip.sh`](tests/shard_roundtrip/verify_shard_roundtrip.sh) (`./scripts/build_phase.sh --phase 18`)
- **CI Gate:** `phase18-shard-roundtrip` in `.github/workflows/rorn-ci.yml`

## Phase 19 — `.rir` Bytecode Round-Trip, Determinism & Varint Integrity

Phase 19 verifies byte-for-byte `.rir` determinism, canonical ULEB128 varints,
deduplicated symbol ordering, `RORI` header validation, and rejection of
malformed/truncated binary fixtures inside the unified runner and CI workflow
(no `phase19.yml` or `build_phase19.sh`).

- **Determinism Policy:** [`spec/rir_verify/determinism_policy.md`](spec/rir_verify/determinism_policy.md)
- **Sample Inputs:** [`tests/rir_roundtrip/sample_inputs.txt`](tests/rir_roundtrip/sample_inputs.txt)
- **Negative Fixtures:** [`tests/rir_roundtrip/fixtures/`](tests/rir_roundtrip/fixtures/)
- **Round-Trip Verifier:** [`tests/rir_roundtrip/verify_rir_roundtrip.sh`](tests/rir_roundtrip/verify_rir_roundtrip.sh)
- **CI Gate:** `phase19-rir-roundtrip` in `.github/workflows/rorn-ci.yml`

## Phase 20 — Final Offline Release Audit & Zero-Drift Handoff

Phase 20 provides the final milestone-readiness record and validates the
consolidated Phase 0–20 release surface, offline-only manifests, pinned
handoff metadata, Android ABI coverage, and `.rir` / `.rshard` handoff policy.

- **Offline Sign-Off:** [`release/handoff/offline_signoff.md`](release/handoff/offline_signoff.md)
- **Handoff Manifest:** [`release/handoff/handoff_manifest.json`](release/handoff/handoff_manifest.json)
- **Release Gate:** [`tests/release_gate/verify_release_gate.sh`](tests/release_gate/verify_release_gate.sh)
- **CI Gate:** `phase20-release-gate` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/release_gate/verify_release_gate.sh
./scripts/build_phase.sh --phase 20
./tests/release_gate/verify_release_gate.sh
```

## Phase 21 — Multi-System Offline Architecture Matrix

Phase 21 unifies compiler/`.rir`, `.rshard`, C-ABI, Android JNI, Wasm/WIT,
binding, and benchmark/telemetry subsystems under one deterministic offline
matrix and end-to-end verification gate (no `phase21.yml` or
`build_phase21.sh`).

- **Subsystem Matrix:** [`systems/matrix/subsystems.json`](systems/matrix/subsystems.json)
- **Cross-System Invariants:** [`systems/matrix/cross_system_invariants.md`](systems/matrix/cross_system_invariants.md)
- **ABI Marker List:** [`tests/systems_gate/abi_symbols.txt`](tests/systems_gate/abi_symbols.txt)
- **Systems Gate:** [`tests/systems_gate/verify_systems_matrix.sh`](tests/systems_gate/verify_systems_matrix.sh)
- **CI Gate:** `phase21-systems-matrix` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/systems_gate/verify_systems_matrix.sh
./scripts/build_phase.sh --phase 21
./tests/systems_gate/verify_systems_matrix.sh
```

## Phase 22 — Fault Injection, Memory Budgets & Cross-ABI Parity

Phase 22 verifies fault injection for corrupted `.rir` tails, `.rshard` CRC
rollback, deterministic RAM-budget rejection, JNI fallback routing, and
C-ABI/Wasm/binding status parity across one consolidated offline gate.

- **Fault Contracts:** [`systems/faults/fault_contracts.json`](systems/faults/fault_contracts.json)
- **Compaction & Budget Policy:** [`systems/faults/compaction_and_budgets.md`](systems/faults/compaction_and_budgets.md)
- **Fault Matrix:** [`tests/fault_matrix/verify_fault_matrix.sh`](tests/fault_matrix/verify_fault_matrix.sh)
- **CI Gate:** `phase22-fault-matrix` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/fault_matrix/verify_fault_matrix.sh
./scripts/build_phase.sh --phase 22
./tests/fault_matrix/verify_fault_matrix.sh
```

## Phase 23 — Live Offline Binary, C-ABI & Runtime Smoke

Phase 23 executes the live offline runtime checks: C-ABI header symbol linting,
portable C header syntax, local Cargo metadata, WIT/status parity, and Android
multi-ABI smoke contract validation (no `phase23.yml` or `build_phase23.sh`).

- **Portable C-ABI Header:** [`bridge/include/rorn_abi.h`](bridge/include/rorn_abi.h)
- **Runtime ABI Contract:** [`tests/runtime_smoke/abi_contract.json`](tests/runtime_smoke/abi_contract.json)
- **Runtime Smoke Gate:** [`tests/runtime_smoke/verify_runtime_smoke.sh`](tests/runtime_smoke/verify_runtime_smoke.sh)
- **CI Gate:** `phase23-runtime-smoke` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/runtime_smoke/verify_runtime_smoke.sh
./scripts/build_phase.sh --phase 23
./tests/runtime_smoke/verify_runtime_smoke.sh
```

## Phase 24 — Rust `.rir` Decoder, WIT Contract & Binding Smoke

Phase 24 provides a std-only Rust `.rir` decoder test crate, WIT/C-ABI status
parity, and Python/JavaScript/Kotlin/Swift binding manifests for offline smoke
verification (no `phase24.yml` or `build_phase24.sh`).

- **WIT Contract:** [`interop/wasm/rorn_contract.wit`](interop/wasm/rorn_contract.wit)
- **Rust Decoder Crate:** [`tests/rir_decoder_rs/Cargo.toml`](tests/rir_decoder_rs/Cargo.toml)
- **Decoder Tests:** [`tests/rir_decoder_rs/src/lib.rs`](tests/rir_decoder_rs/src/lib.rs)
- **Binding Targets:** [`tests/bindings_smoke/binding_targets.json`](tests/bindings_smoke/binding_targets.json)
- **Binding Smoke Gate:** [`tests/bindings_smoke/verify_bindings_smoke.sh`](tests/bindings_smoke/verify_bindings_smoke.sh)
- **CI Gate:** `phase24-decoder-bindings` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/bindings_smoke/verify_bindings_smoke.sh
./scripts/build_phase.sh --phase 24
./tests/bindings_smoke/verify_bindings_smoke.sh
```

## Phase 25 — Rust `.rshard` Engine, CRC/Rollback & Offline VM

Phase 25 provides a std-only `.rshard` framing/ledger/compaction test engine
and minimal `.rir` push/add/halt VM with RAM-budget and bounds checks.

- **Shard Engine Crate:** [`tests/shard_engine_rs/Cargo.toml`](tests/shard_engine_rs/Cargo.toml)
- **Shard Engine & VM:** [`tests/shard_engine_rs/src/lib.rs`](tests/shard_engine_rs/src/lib.rs)
- **Shard/VM Gate:** [`tests/vm_smoke/verify_shard_and_vm.sh`](tests/vm_smoke/verify_shard_and_vm.sh)
- **CI Gate:** `phase25-shard-vm-gate` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/vm_smoke/verify_shard_and_vm.sh
./scripts/build_phase.sh --phase 25
./tests/vm_smoke/verify_shard_and_vm.sh
```

## Phase 26 — C-ABI Rust Bridge & Multi-Language Interop Parity

Phase 26 supplies a dependency-free Rust FFI bridge plus Python `ctypes`,
JavaScript ESM, Kotlin JNI, and Swift wrappers with aligned status codes,
buffer ownership, and Android ABI contracts.

- **Rust FFI Bridge:** [`bridge/ffi_rs/Cargo.toml`](bridge/ffi_rs/Cargo.toml)
- **C-ABI Header:** [`bridge/include/rorn_abi.h`](bridge/include/rorn_abi.h)
- **Wasm/WIT Contract:** [`interop/wasm/rorn_contract.wit`](interop/wasm/rorn_contract.wit)
- **Interop Wrappers:** [`interop/python/rorn_ctypes.py`](interop/python/rorn_ctypes.py), [`interop/js/rorn_contract.mjs`](interop/js/rorn_contract.mjs), [`interop/android/RornBridge.kt`](interop/android/RornBridge.kt), [`interop/swift/RornBridge.swift`](interop/swift/RornBridge.swift)
- **ABI Parity Gate:** [`tests/abi_parity/verify_abi_parity.sh`](tests/abi_parity/verify_abi_parity.sh)
- **CI Gate:** `phase26-abi-parity` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/abi_parity/verify_abi_parity.sh
./scripts/build_phase.sh --phase 26
./tests/abi_parity/verify_abi_parity.sh
```

```bash
chmod +x tests/rir_roundtrip/verify_rir_roundtrip.sh
./scripts/build_phase.sh --phase 19
./tests/rir_roundtrip/verify_rir_roundtrip.sh
```

## Phase 27 — Offline Benchmarks, Self-Host Smoke & Release-RC Gate

Phase 27 establishes the final offline benchmark and release-candidate
consolidation surface. It pins source-compaction and RAM-reduction targets,
records RORI/RSHD provenance and the 4 Android ABIs, summarizes existing
`.ror` source sizes, and verifies the three std-only Rust test crates.

- **Benchmark Targets:** [`bench/suite/budget_targets.json`](bench/suite/budget_targets.json)
- **RC Manifest:** [`release/v1_rc/rc_manifest.json`](release/v1_rc/rc_manifest.json)
- **Release-Bench Gate:** [`tests/release_bench/verify_release_bench.sh`](tests/release_bench/verify_release_bench.sh)
- **CI Gate:** `phase27-release-bench` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/release_bench/verify_release_bench.sh
./scripts/build_phase.sh --phase 27
./tests/release_bench/verify_release_bench.sh
```

## Phase 28 — Final Offline Production Cutover & v1.0 Release Lock

Phase 28 verifies the final v1.0.0 cutover surface: the release manifest and
sign-off, offline Cargo checks across the FFI, `.rir` decoder, and `.rshard`
VM crates, live `RORI` compilation when `rorc` exists, ABI/WIT and Android
handoff prerequisites, and consolidated CI/script hygiene.

- **Cutover Sign-Off:** [`release/v1_0/v1_0_signoff.md`](release/v1_0/v1_0_signoff.md)
- **Cutover Manifest:** [`release/v1_0/cutover_manifest.json`](release/v1_0/cutover_manifest.json)
- **Cutover Gate:** [`tests/cutover_gate/verify_cutover_gate.sh`](tests/cutover_gate/verify_cutover_gate.sh)
- **CI Gate:** `phase28-cutover-gate` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/cutover_gate/verify_cutover_gate.sh
./scripts/build_phase.sh --phase 28
./tests/cutover_gate/verify_cutover_gate.sh
```

## Phase 29 — Offline Artifact Packaging & Manifest Lock

Phase 29 locks critical Rorn v1.0.1 release contract and crate files to
deterministic SHA-256 digests, verifies clean `--all` dispatch through Phase 29,
and rejects legacy phase runners/workflows and committed `.env` files.

- **Artifact Policy:** [`release/v1_0_1/artifact_policy.md`](release/v1_0_1/artifact_policy.md)
- **Canonical Lock Targets:** [`release/v1_0_1/lock_targets.txt`](release/v1_0_1/lock_targets.txt)
- **Artifact-Lock Gate:** [`tests/artifact_lock/verify_artifact_lock.sh`](tests/artifact_lock/verify_artifact_lock.sh)
- **CI Gate:** `phase29-artifact-lock` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/artifact_lock/verify_artifact_lock.sh
./scripts/build_phase.sh --phase 29
./tests/artifact_lock/verify_artifact_lock.sh
```

## Phase 30 — End-to-End Offline Execution & Tag-Ready Handoff

Phase 30 defines and verifies the final offline execution handoff: artifact
lock, optional local-cache Cargo tests, Python `ctypes` smoke checks, `.ror`
sample-size/magic reporting, consolidated `--all` dispatch, Android fallback
rules, and zero-network/tag readiness.

- **E2E Runbook:** [`release/v1_0_2/e2e_runbook.md`](release/v1_0_2/e2e_runbook.md)
- **E2E Offline Gate:** [`tests/e2e_offline/verify_e2e_offline.sh`](tests/e2e_offline/verify_e2e_offline.sh)
- **CI Gate:** `phase30-e2e-offline` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/e2e_offline/verify_e2e_offline.sh
./scripts/build_phase.sh --phase 30
./tests/e2e_offline/verify_e2e_offline.sh
```

## Phase 31 — `.ror` Byte-Budget & Self-Host Compiler Smoke

Phase 31 audits compact Rorn source fixtures against the 1–2 KB target and
5 KB baseline, verifies example/self-host presence and cross-platform artifact
readiness, and keeps Android fallback-only and `RORI`/`RSHD` invariants intact.

- **Budget Policy:** [`release/v1_0_3/budget_policy.md`](release/v1_0_3/budget_policy.md)
- **Budget & Self-Host Gate:** [`tests/budget_selfhost/verify_budget_selfhost.sh`](tests/budget_selfhost/verify_budget_selfhost.sh)
- **CI Gate:** `phase31-budget-selfhost` in `.github/workflows/rorn-ci.yml`

```bash
chmod +x tests/budget_selfhost/verify_budget_selfhost.sh
./scripts/build_phase.sh --phase 31
./tests/budget_selfhost/verify_budget_selfhost.sh
```

## Phase 32 — Final Offline Finish & v1.0.0 Readiness

Phase 32 locks the consolidated Codespaces-ready offline release surface:
phase 32 dispatch, one workflow, one runner, existing verifier execution,
optional std-only Cargo test execution, Python `ctypes` smoke checks, and
zero-stray-file/zero-`.env` verification.

- **Final Finish Report:** [`release/v1_0_4/final_finish_report.md`](release/v1_0_4/final_finish_report.md)
- **Codespaces Finish Gate:** [`tests/codespaces_finish/run_codespaces_finish.sh`](tests/codespaces_finish/run_codespaces_finish.sh)
- **CI Gate:** `phase32-codespaces-finish` in `.github/workflows/rorn-ci.yml`

```bash
cd rorn
chmod +x scripts/build_phase.sh tests/codespaces_finish/run_codespaces_finish.sh
./scripts/build_phase.sh --phase 32
./tests/codespaces_finish/run_codespaces_finish.sh
./scripts/build_phase.sh --all
```