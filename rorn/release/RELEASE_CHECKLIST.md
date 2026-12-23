# Rorn Release Checklist

Run every gate below inside `rorn/` before cutting a GitHub release tag (e.g., `v0.1.0`). Record skipped platform checks honestly if a target SDK is not installed on the release host.

## 1. Hygiene & Offline Build Gate

- [ ] Working tree is clean outside intended release changes; no stray files created outside `rorn/`.
- [ ] Zero third-party crate dependencies added to `Cargo.toml` manifests (`std`/`core` only).
- [ ] Zero `.env` secrets, API keys, or runtime network downloads introduced anywhere in `rorn/`.
- [ ] Run the unified verification gates:
  - [ ] `./scripts/freeze_check.sh`
  - [ ] `./scripts/build_phase.sh --phase 1`
  - [ ] `./scripts/build_phase.sh --phase 6`
- [ ] Run `cargo test --offline` across all workspace crates (`compiler`, `tooling/rorc`, `bridge`, `runtime`, `ai`, `bench`).
- [ ] Verify `rorc check` succeeds on every `.ror` file in `stdlib/` and `examples/` (note: confirm `examples/tiny_growable_ai.ror` is populated if intended for the release demo).

## 2. ABI & Cross-Language Safety Gate

- [ ] `./tests/verify_abi.sh` passes (`RORN_ABI_VERSION == 1u` matches header and `bridge/c_abi/src/lib.rs`).
- [ ] `examples/cross_lang_demo/run_demo.sh` compiles and passes against the built `librorn_bridge` artifact.
- [ ] `tests/fuzz_like_inputs.rs` passes with zero panics or OOMs on malformed `.ror` and `.rir` inputs.
- [ ] Confirm `rorn_free_buf` ownership contract is unchanged in Python, JS/Wasm, Kotlin, and Swift bindings.

## 3. Android Multi-ABI & Platform Packaging Gate

Verify against `runtime/targets/android/abis.md` and `tooling/packager/manifest_check.sh`:

- [ ] `arm64-v8a` (`aarch64-linux-android`): built with NDK, symbols stripped, 16 KB page-size ELF alignment (`-Wl,-z,max-page-size=16384`).
- [ ] `armeabi-v7a` (`armv7-linux-androideabi`): built and stripped cleanly.
- [ ] `x86` (`i686-linux-android`): built and stripped cleanly.
- [ ] `x86_64` (`x86_64-linux-android`): built and stripped cleanly.
- [ ] `./tooling/packager/manifest_check.sh` passes for every target artifact directory.
- [ ] Confirm optional iOS XCFramework (`runtime/targets/ios/xcframework_plan.md`), desktop, and Wasm target notes match the release version.

## 4. Benchmark & Telemetry Integrity Gate

- [ ] Run `./bench/scripts/run_benchmarks.sh` on reference hardware.
- [ ] Verify `bench/profiles/baseline_contract.json` contains **only measured numbers** (leave unmeasured fields `null`; never fabricate ratios or throughput).
- [ ] Record exact OS, CPU, RAM, Rust compiler version, and whether binaries were stripped when publishing benchmark results.

## 5. Reproducible Archive & Checksums Gate

- [ ] Run `./release/package_release.sh --version <X.Y.Z>`.
- [ ] Inspect generated `dist/rorn-<X.Y.Z>.tar.gz` contents (`spec/`, `schemas/`, `stdlib/`, `examples/`, `scripts/`).
- [ ] Verify checksum locally: `sha256sum -c dist/rorn-<X.Y.Z>.tar.gz.sha256` (or `shasum -a 256 -c`).
- [ ] Optionally rebuild the archive cleanly and verify identical SHA-256 digest when using GNU `tar` + `gzip -n`.
- [ ] Tag and publish release commit (`git tag -a v<X.Y.Z> -m "Rorn v<X.Y.Z>"`) and attach the archive + `.sha256` checksum file.

## 6. Phase 8: Native Kernels, Multi-ABI Matrix & Unified CI Gate

- [ ] Confirm `.github/workflows/rorn-ci.yml` is the **only** workflow under `.github/workflows/` (no leftover `phase1.yml`–`phase7.yml` files).
- [ ] Run `./scripts/build_phase.sh --phase 8` and confirm `release/matrix/targets_matrix.json` covers all 4 Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), desktop OS targets (`linux`, `macos`, `windows`), and `wasm32-unknown-unknown`.
- [ ] Run `./ai/kernels_native/verify_kernels.sh` and verify scalar baseline symbols (`quant_stub.rs`) and `cargo test -p rorn_ai --offline` pass.
- [ ] Confirm any future `NEON`/`AVX2` SIMD or `WGSL`/Vulkan kernel matches `quant_stub::dequantize_dot_approx` within `ai/kernels_native/README.md` equivalence tolerances and falls back cleanly when intrinsics are unavailable.
- [ ] For Phase 9+ changes, append new jobs/steps directly to `.github/workflows/rorn-ci.yml` and update existing docs/checklists in place instead of creating new `phaseN.yml` files.

## 7. Phase 9: Unified Build Script & E2E Verification Gate

- [ ] Confirm `scripts/build_phase.sh` is the **only** phase build runner under `scripts/` (no leftover `build_phase1.sh`–`build_phase8.sh` files; `scripts/freeze_check.sh` remains for Phase 0).
- [ ] Run `./scripts/build_phase.sh --all` (or `--phase <1-9>` / `--check-only` for targeted checks).
- [ ] Run `./tests/e2e/run_e2e.sh` and confirm every entry in `tests/e2e/smoke_matrix.txt` is present, non-empty, and passes `rorc check`.
- [ ] Complete artifact audit checks per `release/verify/artifact_audit.md` (reproducible archive SHA-256, ABI symbol parity, rollback triggers).
- [ ] For Phase 10+ changes, append new phase checks directly to `scripts/build_phase.sh` and `.github/workflows/rorn-ci.yml` instead of creating new `build_phaseN.sh` or `phaseN.yml` files.

## 8. Phase 10: Production Release Candidate (`v1.0.0-rc1`) & Ecosystem Freeze Gate

- [ ] Review architecture and offline onboarding docs: `docs/ARCHITECTURE.md` and `docs/QUICKSTART.md`.
- [ ] Review `release/rc1/SECURITY_AUDIT.md` and `release/rc1/CHANGELOG.md`; resolve or explicitly waive pre-GA blockers (empty `.ror` stdlib/example files, leftover `scripts/build_phase8.sh`, `MAX_PARSE_DEPTH` recursion limit).
- [ ] Run `./scripts/build_phase.sh --phase 10` and verify `release/rc1/rc1_manifest.json` validates offline (`version: "1.0.0-rc1"`, `phases_completed: 0..10`, Android multi-ABI targets included).
- [ ] Confirm `.github/workflows/rorn-ci.yml` includes `phase10-rc-gate` with zero leftover `phase*.yml` workflows or `build_phase[0-9]*.sh` scripts before tagging `v1.0.0-rc1`.
- [ ] Run `cargo test --workspace --offline` and `./tests/e2e/run_e2e.sh` on a host with `cargo`/`rustc` installed before promoting `v1.0.0-rc1` to GA `v1.0.0`.

## 9. Phase 11: General Availability (`v1.0.0` GA) Final Sign-Off Gate

- [ ] Review release notes [`release/ga/NOTES.md`](ga/NOTES.md) and offline registry rules [`registry_local/README.md`](../registry_local/README.md).
- [ ] Run `./scripts/build_phase.sh --phase 11` (which runs `release/ga/verify_ga.sh`) and confirm both `registry_local/index.json` and `release/ga/ga_manifest.json` validate offline (`version: "1.0.0"`, `checksum_policy: "sha256"`, `phases_completed: 0..11`).
- [ ] Confirm zero leftover `phase*.yml` workflows or `build_phase[0-9]*.sh` scripts remain before tagging `v1.0.0`.
- [ ] Resolve every open RC1 blocker listed in `release/rc1/SECURITY_AUDIT.md` (empty `.ror` files, `scripts/build_phase8.sh`, offline Rust test pass) and verify Android multi-ABI (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`) field checks on target hardware.
- [ ] Build and verify the deterministic GA archive: `./release/package_release.sh --version 1.0.0 && sha256sum -c dist/rorn-1.0.0.tar.gz.sha256`.

## 10. Phase 12: LTS Maintenance & Backward-Compatibility Gate (`1.0.x`)

- [ ] Review [`release/lts/LTS_POLICY.md`](lts/LTS_POLICY.md) and follow [`release/lts/backport_checklist.md`](lts/backport_checklist.md) for every post-GA `1.0.x` patch.
- [ ] Run `./scripts/build_phase.sh --phase 12` (invokes `tests/compat/check_lts_compat.sh`) and confirm all frozen C-ABI v1 symbols and status constants in `tests/compat/abi_baseline_v1.txt` remain present in `bridge/c_abi/rorn_abi.h`.
- [ ] Confirm `release/ga/ga_manifest.json` stays intact (`version: "1.0.0"`, `abi_version: 1`, `ir_version: 1`) and zero leftover `phase*.yml` or `build_phase[0-9]*.sh` files exist.
- [ ] Keep `phase12-lts-compat` green on every `push`, `pull_request`, `workflow_dispatch`, and `v1.0.*` tag in `.github/workflows/rorn-ci.yml`.

## 11. Phase 13: Offline Diagnostics Bundle & Checksum Hygiene Gate

- [ ] Review [`tooling/diag/README.md`](../tooling/diag/README.md) and confirm `tooling/diag/bundle_spec.json` enforces `telemetry_allowed: false`, `network_calls_allowed: false`, and `env_reads_allowed: false`.
- [ ] Run `./scripts/build_phase.sh --phase 13` (executes `tooling/diag/collect_offline_diag.sh --dry-run`) and verify all included artifacts and `.ror`/`.rir` size metadata report cleanly with no secrets or absolute host paths.
- [ ] Follow [`release/verify/phase13/checksum_policy.md`](verify/phase13/checksum_policy.md) (`sha256sum -c` / `shasum -a 256 -c`) before attaching any release tarball.
- [ ] Confirm zero leftover `phase*.yml` or `build_phase[0-9]*.sh` files exist (`phase13-diag-verify` in `.github/workflows/rorn-ci.yml`).

## 12. Phase 14: Multi-ABI Smoke Harness & Matrix Guard Gate

- [ ] Review [`release/matrix/phase14/matrix_guard.md`](matrix/phase14/matrix_guard.md) before adding or deprecating any target ABI.
- [ ] Run `./scripts/build_phase.sh --phase 14` (invokes `tests/abi_smoke/run_abi_smoke.sh`) and confirm all 4 Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), 3 desktop targets, and `wasm32-unknown-unknown` appear in `release/matrix/targets_matrix.json`.
- [ ] Confirm all 5 frozen C-ABI v1 symbols remain declared in `bridge/c_abi/rorn_abi.h` and `rustup` target availability is reported honestly without failing offline hosts.
- [ ] Confirm zero leftover `phase*.yml` or `build_phase[0-9]*.sh` files exist (`phase14-abi-smoke` in `.github/workflows/rorn-ci.yml`).

## 13. Phase 15: Reproducible Archive & Zero-Drift Packaging Gate

- [ ] Review [`release/archive_gate/policy.md`](archive_gate/policy.md) (`SOURCE_DATE_EPOCH`, GNU `tar` normalized metadata, `gzip -n`, SHA-256 fallbacks, excluded `target/`/`dist/`/`.env`).
- [ ] Run `./scripts/build_phase.sh --phase 15` (invokes `tests/archive_diff/verify_archive_gate.sh`) and confirm all 18 entries in `release/archive_gate/allowlist_roots.txt` exist inside `rorn/`, and review any warned entries outside the allowlist.
- [ ] Confirm zero stray `phase[0-9]*.yml` or `build_phase[0-9]*.sh` files remain (`phase15-archive-gate` in `.github/workflows/rorn-ci.yml`).
- [ ] Confirm `release/package_release.sh` and `release/verify/phase13/checksum_policy.md` are present and reproducible tarball digests match across two clean rebuilds.

## 14. Phase 16: Offline Doc/Schema Drift & Link Integrity Gate

- [ ] Review [`docs/governance/doc_schema_policy.md`](../docs/governance/doc_schema_policy.md) (canonical doc/schema pairing, offline JSON validation, relative-path rule).
- [ ] Run `./scripts/build_phase.sh --phase 16` (invokes `tests/doc_drift/check_doc_drift.sh`) and confirm all 12 entries in `tests/doc_drift/required_docs.txt` exist and all JSON files under `required_docs.txt` and `release/` parse cleanly.
- [ ] Review any warned stale/broken relative references in `README.md` or `docs/*.md` (e.g., historical `scripts/build_phase1.sh` / `scripts/build_phase8.sh`).
- [ ] Confirm zero stray `phase[0-9]*.yml` or `build_phase[0-9]*.sh` files remain (`phase16-doc-drift` in `.github/workflows/rorn-ci.yml`).

## 15. Phase 17: Offline Provenance & Dependency Hygiene Gate

- [ ] Review [`release/provenance/policy.md`](provenance/policy.md) (Rust `std`/`core`-only workspace, zero `git =` / registry dependencies, zero `.env` files).
- [ ] Run `./scripts/build_phase.sh --phase 17` (invokes `tests/hygiene/check_hygiene.sh`) and confirm all 7 approved manifests in `release/provenance/allowed_manifests.txt` exist with zero external dependencies.
- [ ] Confirm zero committed `.env` files (excluding `.env.example`) exist anywhere inside `rorn/`.
- [ ] Confirm zero stray `phase[0-9]*.yml` or `build_phase[0-9]*.sh` files remain (`phase17-hygiene-gate` in `.github/workflows/rorn-ci.yml`).

## 16. Phase 18: Shard-Manifest Round-Trip & Zero-Corruption Gate

- [ ] Review [`ai/recovery/recovery_policy.md`](../ai/recovery/recovery_policy.md) (atomic write-temp -> `fsync` -> rename sequence, `RSHD` / CRC-32 rollback rules, duplicate shard-ID rejection, schema alignment note).
- [ ] Run `./scripts/build_phase.sh --phase 18` (invokes `tests/shard_roundtrip/verify_shard_roundtrip.sh`) and confirm `sample_manifest.json` passes syntax, unique shard ID, and `total_params == sum(param_delta)` checks.
- [ ] Run `cargo test -p rorn_ai --offline` on a host with `cargo` installed before shipping `.rshard` engine changes.
- [ ] Confirm zero stray `phase[0-9]*.yml` or `build_phase[0-9]*.sh` files remain (`phase18-shard-roundtrip` in `.github/workflows/rorn-ci.yml`).

## 17. Phase 19: `.rir` Bytecode Round-Trip, Determinism & Varint Integrity Gate

- [ ] Review [`spec/rir_verify/determinism_policy.md`](../spec/rir_verify/determinism_policy.md) (identical source + flag yields byte-identical `RORI`/ULEB128/symbol-table output and SHA-256).
- [ ] Run `./scripts/build_phase.sh --phase 19` and `./tests/rir_roundtrip/verify_rir_roundtrip.sh`.
- [ ] Confirm `schemas/rir-header.schema.json` validates offline and every path in `tests/rir_roundtrip/sample_inputs.txt` exists inside `rorn/`.
- [ ] Verify repeated `rorc build` artifacts have matching magic, byte-for-byte `cmp -s` equality, and matching SHA-256 when `target/debug/rorc` or `target/release/rorc` is available.
- [ ] Confirm truncated-header, bad-magic, and 64-bit varint-overflow fixtures reject for their documented reasons.
- [ ] Confirm no `phase19.yml`, `build_phase19.sh`, or other `phase[0-9]*.yml` / `build_phase[0-9]*.sh` consolidation leaks remain (`phase19-rir-roundtrip` in `.github/workflows/rorn-ci.yml`).

## 18. Phase 20: Final Offline Release Audit & Zero-Drift Handoff Gate

- [ ] Review [`release/handoff/offline_signoff.md`](handoff/offline_signoff.md) and the pinned [`release/handoff/handoff_manifest.json`](handoff/handoff_manifest.json) (Phases 0–20, offline-only, C-ABI v1, `.rir` RORI, `.rshard` RSHD, and all 4 Android ABIs).
- [ ] Run `./scripts/build_phase.sh --phase 20` and `./tests/release_gate/verify_release_gate.sh`.
- [ ] Confirm `scripts/build_phase.sh --all` references every phase through 20 and `.github/workflows/rorn-ci.yml` contains `phase20-release-gate`.
- [ ] Confirm zero third-party/crates.io/git dependencies, zero runtime network calls, zero `.env` requirements, and zero committed `.env` files.
- [ ] Confirm no `phase20.yml`, `build_phase20.sh`, or any `phase[0-9]*.yml` / `build_phase[0-9]*.sh` consolidation leaks remain.

## 19. Phase 21: Multi-System Offline Architecture, ABI/JNI/Shard/Wasm Gate

- [ ] Review [`systems/matrix/subsystems.json`](../systems/matrix/subsystems.json) and [`systems/matrix/cross_system_invariants.md`](../systems/matrix/cross_system_invariants.md) for compiler, shard, C-ABI, Android JNI, Wasm/WIT, bindings, and benchmark parity.
- [ ] Run `./scripts/build_phase.sh --phase 21` and `./tests/systems_gate/verify_systems_matrix.sh`.
- [ ] Confirm all 7 subsystems declare `offline_only: true`, all 4 Android ABIs are present, and no hidden mutable ABI state or network fallback exists.
- [ ] Scan `rorn_abi.h` against `tests/systems_gate/abi_symbols.txt`; missing future bridge markers must be reported clearly, not silently ignored.
- [ ] Confirm `.rir` RORI and `.rshard` RSHD execution/append invariants remain aligned across C-ABI, JNI, and Wasm boundaries.
- [ ] Confirm no `phase21.yml`, `build_phase21.sh`, or any `phase[0-9]*.yml` / `build_phase[0-9]*.sh` consolidation leaks remain.

## 20. Phase 22: Fault Injection, Memory-Budget & Cross-ABI Parity Gate

- [ ] Review [`systems/faults/fault_contracts.json`](../systems/faults/fault_contracts.json) and [`systems/faults/compaction_and_budgets.md`](../systems/faults/compaction_and_budgets.md).
- [ ] Run `./scripts/build_phase.sh --phase 22` and `./tests/fault_matrix/verify_fault_matrix.sh`.
- [ ] Confirm corrupted `.rir` tails return `ERR_RIR_TRUNCATED` with zero partial commit.
- [ ] Confirm `.rshard` CRC mismatch returns `ERR_SHARD_CRC` and restores the prior immutable manifest.
- [ ] Confirm RAM-budget overflow returns `ERR_MEM_BUDGET` before OOM and JNI fallback occurs only on explicit primary errors across all four Android ABIs.
- [ ] Confirm C-ABI, WIT, and host-binding status codes remain `0|1|2|3|4|5` and no `phase22.yml`, `build_phase22.sh`, or legacy phase runner/workflow remains.

## 21. Phase 23: Live Offline Binary, C-ABI Header & Runtime Smoke Gate

- [ ] Review [`bridge/include/rorn_abi.h`](../bridge/include/rorn_abi.h) and [`tests/runtime_smoke/abi_contract.json`](../runtime_smoke/abi_contract.json) for status-code and exported-symbol parity.
- [ ] Run `./scripts/build_phase.sh --phase 23` and `./tests/runtime_smoke/verify_runtime_smoke.sh`.
- [ ] Confirm every symbol in `tests/systems_gate/abi_symbols.txt` appears in `rorn_abi.h`.
- [ ] If a C compiler is available, confirm the temporary smoke translation unit passes `-Wall -Wextra -Werror -fsyntax-only`.
- [ ] If Cargo is available, confirm `cargo metadata --offline --no-deps` passes or is clearly skipped for an incomplete/offline-cache host.
- [ ] Confirm no `phase23.yml`, `build_phase23.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain.

## 22. Phase 24: Rust `.rir` Decoder, WIT Contract & Binding Parity Gate

- [ ] Review [`interop/wasm/rorn_contract.wit`](../interop/wasm/rorn_contract.wit), [`tests/rir_decoder_rs/src/lib.rs`](../tests/rir_decoder_rs/src/lib.rs), and [`tests/bindings_smoke/binding_targets.json`](../tests/bindings_smoke/binding_targets.json).
- [ ] Run `./scripts/build_phase.sh --phase 24` and `./tests/bindings_smoke/verify_bindings_smoke.sh`.
- [ ] Confirm the Rust decoder rejects truncated/wrong-magic/unsupported headers, truncated/overflowing varints, malformed symbols, and out-of-range symbol indices.
- [ ] Confirm sample `.rir` re-encoding is byte-identical across repeated runs.
- [ ] Confirm WIT/ABI status parity and all four Kotlin JNI Android ABIs remain aligned with fallback-only routing.
- [ ] Confirm no `phase24.yml`, `build_phase24.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain.

## 23. Phase 25: `.rshard` Engine, CRC/Rollback & Offline VM Gate

- [ ] Review [`ai/recovery/recovery_policy.md`](../ai/recovery/recovery_policy.md), [`systems/faults/fault_contracts.json`](../systems/faults/fault_contracts.json), and [`tests/shard_engine_rs/src/lib.rs`](../tests/shard_engine_rs/src/lib.rs).
- [ ] Run `./scripts/build_phase.sh --phase 25` and `./tests/vm_smoke/verify_shard_and_vm.sh`.
- [ ] Confirm `RSHD` framing, CRC-32, duplicate-ID rejection, rollback, and deterministic compaction preserve parameter totals.
- [ ] Confirm the `.rir` VM rejects stack underflow, instruction bounds faults, and RAM-budget overflow.
- [ ] Confirm no `phase25.yml`, `build_phase25.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain.

## 24. Phase 26: Multi-Language C-ABI & Multi-ABI Interop Gate

- [ ] Review [`bridge/include/rorn_abi.h`](../bridge/include/rorn_abi.h), [`bridge/ffi_rs/src/lib.rs`](../bridge/ffi_rs/src/lib.rs), and [`interop/wasm/rorn_contract.wit`](../interop/wasm/rorn_contract.wit) for status and ABI parity.
- [ ] Run `./scripts/build_phase.sh --phase 26` and `./tests/abi_parity/verify_abi_parity.sh`.
- [ ] Confirm Python `ctypes` live calls pass against the offline-built shared library when available; otherwise verify constant parity.
- [ ] Confirm JavaScript, Kotlin JNI, and Swift wrappers use matching status values and documented buffer lifetimes.
- [ ] Confirm Kotlin supports `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`, with fallback only under the documented routing policy.
- [ ] Confirm no `phase26.yml`, `build_phase26.sh`, or legacy per-phase workflow/runner files remain.

## 25. Phase 27: Offline Benchmarks, Self-Host Smoke & Release-RC Gate

- [ ] Review [`bench/suite/budget_targets.json`](../bench/suite/budget_targets.json) and [`release/v1_rc/rc_manifest.json`](v1_rc/rc_manifest.json) for the 2 KB source target, 5 KB baseline, 10x minimum RAM-reduction reporting target, RORI/RSHD provenance, and all 4 Android ABIs.
- [ ] Run `./scripts/build_phase.sh --phase 27` and `./tests/release_bench/verify_release_bench.sh`.
- [ ] Confirm every existing `.ror` file under `examples/` and `selfhost/` is measurable; absent inputs are an explicit clean notice rather than a fabricated benchmark.
- [ ] Confirm the offline Rust FFI, `.rir` decoder, and `.rshard`/VM test crate manifests are present and remain dependency-free.
- [ ] Confirm `.github/workflows/rorn-ci.yml` and `scripts/build_phase.sh` cover Phase 27 and `--all`.
- [ ] Confirm no `phase27.yml`, `build_phase27.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain before final release packaging.

## 26. Phase 28: Final Offline Production Cutover & v1.0.0 Release Lock

- [ ] Review [`release/v1_0/v1_0_signoff.md`](v1_0/v1_0_signoff.md) and [`release/v1_0/cutover_manifest.json`](v1_0/cutover_manifest.json).
- [ ] Run `./scripts/build_phase.sh --phase 28` and `./tests/cutover_gate/verify_cutover_gate.sh`.
- [ ] Confirm `cargo check --offline` succeeds for `bridge/ffi_rs`, `tests/rir_decoder_rs`, and `tests/shard_engine_rs` on a host with Cargo, or record an honest toolchain skip.
- [ ] Confirm `.ror` → `.rir` `RORI` determinism and `.rshard` `RSHD` rollback/compaction evidence pass on a host with `rorc`.
- [ ] Confirm C-ABI, WIT, Python, JavaScript, Kotlin, Swift, and all 4 Android ABIs remain aligned with fallback-only routing.
- [ ] Confirm the cutover manifest pins `version: "1.0.0"`, `phases_covered: "0-28"`, `offline_only: true`, and zero legacy phase workflow/runner files remain. Continue through the Phase 29 artifact-lock gate before release.

## 27. Phase 29: Offline Artifact Packaging, Checksum/Manifest Lock & Clean-Runner Gate

- [ ] Review [`release/v1_0_1/artifact_policy.md`](v1_0_1/artifact_policy.md) and [`release/v1_0_1/lock_targets.txt`](v1_0_1/lock_targets.txt).
- [ ] Run `./scripts/build_phase.sh --phase 29` and `./tests/artifact_lock/verify_artifact_lock.sh`.
- [ ] Confirm every canonical contract/crate path exists and its SHA-256 digest is generated with `sha256sum`, `shasum -a 256`, or Python `hashlib` fallback.
- [ ] Confirm `Rorn v1.0.1` release tagging preserves `RORI`/`RSHD`, C-ABI/Wasm/binding parity, and all 4 Android ABIs without `.env` or external dependencies.
- [ ] Confirm `.github/workflows/rorn-ci.yml` is the only workflow and `scripts/build_phase.sh` is the only phase runner through `--all` and Phase 29.
- [ ] Confirm no `phase29.yml`, `build_phase29.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain.

## 28. Phase 30: End-to-End Offline Execution & Tag-Ready Handoff

- [ ] Review [`release/v1_0_2/e2e_runbook.md`](v1_0_2/e2e_runbook.md) and execute the prescribed artifact-lock → Cargo → ctypes → `--all` → tag order.
- [ ] Run `./scripts/build_phase.sh --phase 30` and `./tests/e2e_offline/verify_e2e_offline.sh`.
- [ ] Run offline Cargo tests for `bridge/ffi_rs`, `tests/rir_decoder_rs`, and `tests/shard_engine_rs` when `RORN_RUN_CARGO_OFFLINE=1` or a vendor-backed `.cargo/config.toml` is present.
- [ ] Run Python `ctypes` constant or live shared-library smoke tests and confirm `.ror`/`.rshard` sample sizes and `RORI`/`RSHD` magic where binaries are available.
- [ ] Confirm all 4 Android ABIs use fallback-only routing and no `.env`, network API, external crate, or runtime download is required.
- [ ] Confirm `phase30-e2e-offline` is green and no `phase30.yml`, `build_phase30.sh`, or legacy phase runner/workflow remains before tagging.

## 29. Phase 31: `.ror` Byte-Budget & Self-Host Compiler Smoke Gate

- [ ] Review [`release/v1_0_3/budget_policy.md`](v1_0_3/budget_policy.md) and [`bench/suite/budget_targets.json`](../bench/suite/budget_targets.json).
- [ ] Run `./scripts/build_phase.sh --phase 31` and `./tests/budget_selfhost/verify_budget_selfhost.sh`.
- [ ] Confirm existing `examples/*.ror` and `selfhost/*.ror` fixtures remain compact and any source over 5120 bytes is reported as a warning.
- [ ] Confirm the 2.0 KB target and 5.0 KB baseline remain aligned with the four Android ABIs.
- [ ] Confirm C-ABI/Wasm/Python/JS/Swift artifact readiness and fallback-only Android routing remain unchanged.
- [ ] Confirm no `phase31.yml`, `build_phase31.sh`, or legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files remain.

## 30. Phase 32: Final Offline CI/Script Lock & v1.0.0 Readiness

- [ ] Review [`release/v1_0_4/final_finish_report.md`](v1_0_4/final_finish_report.md) and run `./tests/codespaces_finish/run_codespaces_finish.sh`.
- [ ] Confirm `./scripts/build_phase.sh --phase 32` and `./scripts/build_phase.sh --all` cover phases 0–32 in the consolidated workflow and runner.
- [ ] Confirm the three std-only Rust manifests run `cargo test --offline` whenever `RORN_RUN_CARGO_OFFLINE=1` or a vendor-backed `.cargo/config.toml` is present; otherwise record a clean SKIP.
- [ ] Confirm the Python `ctypes` smoke, existing verifier scripts, C-ABI/Wasm/binding parity, Android ABIs, and `RORI`/`RSHD` handoff rules remain valid.
- [ ] Confirm zero `.env` files, zero legacy `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files, and zero runtime downloads before tagging `v1.0.0`.

## 31. Phase 33: Type System, Generics, Traits & `Option`/`Result`

- [ ] Run `./scripts/build_phase.sh --phase 33` and confirm accepted type-check fixtures pass and negative fixtures fail with source-span diagnostics (no panic/backtrace).
- [ ] Verify inference, deterministic generic specialization names, trait bounds and implementation signatures, function arity/type errors, and `Option<T>` / `Result<T, E>` including `?` propagation checks.
- [ ] Run `cargo test --offline -p rorn_compiler` and confirm no third-party dependencies were introduced.
- [ ] Confirm Phase 33 remains wired into the consolidated `scripts/build_phase.sh --all` and `.github/workflows/rorn-ci.yml`; do not add `phase33.yml` or `build_phase33.sh`.

## 32. Phase 34: Control Flow, Closures & Pattern Matching

- [ ] Run `./scripts/build_phase.sh --phase 34`; verify all positive fixtures pass and non-exhaustive/unreachable matches and invalid `?` propagation fail with line/column diagnostics and no panic.
- [ ] Verify closure captures and lifted names are deterministic, `Fn<...>` context inference works, by-reference and `move` captures execute correctly, and returning closures are rejected to prevent dangling environments.
- [ ] Verify enum, tuple, struct, OR, guarded and range patterns; range iteration; `if let`; loops; labels; `break`; and `continue` in the compiler/RIR/C smoke checks.
- [ ] Run `cargo test --offline -p rorn_compiler` and confirm no third-party dependencies, runtime downloads, `.env`, or generated phase-specific workflow/runner files were added.
- [ ] Confirm Phase 34 follows Phase 33 in unified `scripts/build_phase.sh --all` and the existing consolidated CI workflow.

## 33. Phase 35: Modules, Visibility & Offline Registry

- [ ] Run `./scripts/build_phase.sh --phase 35`; verify relative module trees resolve and direct/transitive cycles produce full-path diagnostics.
- [ ] Confirm `pub` and `pub(crate)` exports can be imported, private items are rejected, and linked `.rir` bytes are reproducible across repeated offline builds.
- [ ] Verify `registry_local/rorn.lock.json` exactly matches `registry_local/index.json`; tampered SHA-256 entries must fail before loading package code, with no network fallback.
- [ ] Run `cargo test --offline -p rorn_compiler`; check the `RORI` header and generated-C smoke results.
- [ ] Confirm Phase 35 follows Phase 34 in the consolidated `scripts/build_phase.sh` and `rorn-ci.yml`; no phase-specific workflow/runner, `.env`, or generated tracked `target/` artifacts.

## 34. Phase 36: Memory, Ownership & Concurrency

- [ ] Run `./scripts/build_phase.sh --phase 36`; verify use-after-move, overlapping mutable/shared borrows, non-Send task transfers, and unjoined task handles fail with diagnostics and no panic.
- [ ] Verify deterministic reverse-declaration cleanup plans, arena scope rewind after normal return and unwind, bounded channel FIFO/full/close behavior, and task join/panic reporting.
- [ ] Run `cargo test --offline -p rorn_compiler -p rorn_runtime` with no third-party dependencies, runtime downloads, `.env`, or C-ABI changes.
- [ ] Confirm Phase 36 follows Phase 35 in the single `scripts/build_phase.sh` runner and consolidated `.github/workflows/rorn-ci.yml`; no `phase36.yml` or `build_phase36.sh` is added.

## 35. Phase 37: Standard Library Expansion & Tensor/Shard Ops

- [ ] Run `./scripts/build_phase.sh --phase 37`; verify all standard-library and tensor/shard fixture gates pass offline.
- [ ] Verify collection snapshots, UTF-8 slicing/validation, normalized paths, atomic writes, deterministic JSON, monotonic deadlines, and explicit-timeout loopback networking through runtime tests.
- [ ] Verify `.rshard` CRC and exact-length validation, F32/Q8_0 read/write, and shape/stride/index bounds checks; malformed input must fail cleanly.
- [ ] Run `cargo test --offline -p rorn_compiler -p rorn_runtime -p rorn_ai` with no third-party dependencies, runtime downloads, `.env`, or C-ABI changes.
- [ ] Confirm Phase 37 follows Phase 36 in the unified `scripts/build_phase.sh` and existing `rorn-ci.yml`; no phase-specific workflow or runner is added.

## 36. Phase 38: Tooling, Formatter, Diagnostics & LSP

- [ ] Run `./scripts/build_phase.sh --phase 38`; verify `rorc fmt` and `ror fmt` produce idempotent output and preserve comments/string escapes.
- [ ] Verify `fmt --check --diff` leaves input unchanged and returns non-zero with a useful diff when formatting is needed.
- [ ] Verify JSON diagnostics match `tooling/fmt_lsp/diagnostics_schema.json`, including stable codes and 1-based compiler coordinates.
- [ ] Replay LSP initialize, open/change diagnostics, hover, definition, completion, shutdown, and exit over stdio `Content-Length` frames; confirm repeated syntax errors recover without panics.
- [ ] Run `cargo test --offline -p rorn_compiler -p rorn_fmt_lsp -p rorc`; confirm no network, `.env`, or phase-specific workflow/runner was added.
- [ ] Confirm Phase 38 follows Phase 37 in the unified `scripts/build_phase.sh` and existing CI workflow copies.