# Rorn Release Checklist

Run every gate below inside `rorn/` before cutting a GitHub release tag (e.g., `v0.1.0`). Record skipped platform checks honestly if a target SDK is not installed on the release host.

## 1. Hygiene & Offline Build Gate

- [ ] Working tree is clean outside intended release changes; no stray files created outside `rorn/`.
- [ ] Zero third-party crate dependencies added to `Cargo.toml` manifests (`std`/`core` only).
- [ ] Zero `.env` secrets, API keys, or runtime network downloads introduced anywhere in `rorn/`.
- [ ] Run Phase 0–6 verification scripts:
  - [ ] `./scripts/freeze_check.sh`
  - [ ] `./scripts/build_phase1.sh`
  - [ ] `./scripts/build_phase2.sh`
  - [ ] `./scripts/build_phase3.sh`
  - [ ] `./scripts/build_phase4.sh`
  - [ ] `./scripts/build_phase5.sh`
  - [ ] `./scripts/build_phase6.sh`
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
- [ ] Run `./scripts/build_phase8.sh` and confirm `release/matrix/targets_matrix.json` covers all 4 Android ABIs (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), desktop OS targets (`linux`, `macos`, `windows`), and `wasm32-unknown-unknown`.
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