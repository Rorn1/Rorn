# Rorn v1.0.0 Final Offline Finish Report

## Release scope

Rorn v1.0.0 is the consolidated offline production handoff for phases 0–32.
The release contract is frozen through the existing single workflow
`.github/workflows/rorn-ci.yml` and the single phase runner
`scripts/build_phase.sh`.

## Final readiness criteria

- The unified runner dispatches each phase from 1 through 32 and `--all`
  executes the complete registered phase list in ascending order.
- `.github/workflows/rorn-ci.yml` is the only GitHub Actions workflow and runs
  `scripts/build_phase.sh --all` for its consolidated release gate.
- No `phase32.yml`, `build_phase32.sh`, or legacy
  `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files may remain.
- No committed `.env` file or runtime `.env` requirement is allowed.
- No external registry URL, third-party crate, network API, telemetry service,
  runtime download, or cloud dependency is permitted.

## Rust and runtime execution

The std-only `bridge/ffi_rs`, `tests/rir_decoder_rs`, and
`tests/shard_engine_rs` manifests may be tested with
`cargo test --offline` only when Cargo and an explicitly offline-enabled local
cache/toolchain are available. Docker-like or Codespaces environments without
Cargo must report an honest `SKIP`; they must not report a false pass.

The Python `ctypes` contract smoke remains available through
`interop/python/rorn_ctypes.py --self-test`. A live Rust shared-library smoke
may be supplied with `--lib <artifact>`.

## Artifact contracts

The release preserves `RORI` `.rir` determinism and `RSHD` shard framing,
CRC/rollback/compaction invariants, C-ABI/WIT/binding status parity, and Android
fallback-only routing for `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`.
Malformed input and memory-budget rejection must remain observable; fallback
must never conceal a primary implementation error.

## Codespaces final commands

```bash
cd rorn
chmod +x scripts/build_phase.sh tests/codespaces_finish/run_codespaces_finish.sh
./scripts/build_phase.sh --phase 32
./tests/codespaces_finish/run_codespaces_finish.sh
./scripts/build_phase.sh --all
```

## Tag handoff

After all available gates pass and toolchain-dependent skips are recorded,
create the exact v1.0.0 tag and push the commit plus tags:

```bash
git add rorn
git commit -m "Phase 32: final offline finish and CI consolidation"
git tag -a v1.0.0 -m "Rorn v1.0.0 offline release"
git push --follow-tags
```
