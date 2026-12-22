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
- `scripts/build_phase1.sh` — offline verification and end-to-end build script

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
chmod +x scripts/build_phase1.sh
./scripts/build_phase1.sh
```

## Phase 8 & Consolidated CI

Phase 8 adds tiered native kernel specs (`ai/kernels_native/`), a declarative multi-ABI target matrix (`release/matrix/targets_matrix.json`), and consolidates all per-phase GitHub Actions workflows into **one** workflow:

- **Single CI workflow:** `.github/workflows/rorn-ci.yml` replaces `phase1.yml`–`phase7.yml` and runs `structure-and-specs`, `abi-and-contracts`, `offline-rust-tests`, and `phase8-release-gate`.
- **Policy for future phases:** Do **not** add new `phaseN.yml` files; append new jobs/steps to `.github/workflows/rorn-ci.yml` and update existing specs/checklists in place.
- **Local Phase 8 gate:**

```bash
chmod +x scripts/build_phase8.sh ai/kernels_native/verify_kernels.sh
./scripts/build_phase8.sh
```

## Phase 9 & Unified Build Script

All per-phase runners (`build_phase1.sh`–`build_phase8.sh`) are consolidated into **one** unified script: `scripts/build_phase.sh`.

```bash
chmod +x scripts/build_phase.sh tests/e2e/run_e2e.sh

# List all supported phases (1..18)
./scripts/build_phase.sh --list

# Run all phases + offline workspace tests (default)
./scripts/build_phase.sh --all

# Run a single phase or static checks only
./scripts/build_phase.sh --phase 18
./scripts/build_phase.sh --all --check-only

# Run E2E smoke matrix verification directly
./tests/e2e/run_e2e.sh
```

See `release/verify/artifact_audit.md` for reproducible archive, checksum, ABI symbol stability, and rollback criteria.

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