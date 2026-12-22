# Rorn Phase 20 Offline Release Sign-Off

Phase 20 is the final release-readiness gate. A release candidate is ready for
handoff only when every criterion below is reproducible on an offline host.

## Consolidated verification

- Phases 0 through 20 are verified through
  `.github/workflows/rorn-ci.yml` and `scripts/build_phase.sh`.
- `scripts/build_phase.sh --all` runs the complete local gate.
- `scripts/build_phase.sh --phase 20` runs only the final release gate.
- No `phase20.yml`, `build_phase20.sh`, or other per-phase workflow/runner
  files are allowed. Per-phase CI and build automation remains consolidated.

## Offline and dependency policy

- Builds, tests, fixture validation, archive creation, and checksum generation
  make no external network calls and require no API credentials or telemetry.
- No `.env` file or secret is required at runtime. Committed `.env` files are
  forbidden; `.env.example`, if present, is only a documentation template.
- Rust workspace manifests contain only `std`/`core` APIs and local path
  dependencies. No crates.io, git, registry, or downloaded artifact dependency
  is permitted.
- Release registry and provenance records use pinned version entries, and
  archive rebuilds use deterministic metadata and SHA-256 checksums.

## `.rir` and `.rshard` handoff

- `.rir` artifacts use `RORI` magic (`52 4F 52 49`), IR version 1, canonical
  little-endian headers, deduplicated symbol ordering, canonical ULEB128
  varints, and byte-for-byte deterministic output for identical source and
  `strip_debug` inputs.
- Truncated headers, invalid magic, unsupported versions/flags, truncated
  varints, 64-bit overflow, invalid UTF-8, and out-of-range symbol/slot indices
  are rejected.
- `.rshard` artifacts use `RSHD` magic (`52 53 48 44`), protocol version 1,
  bounds/CRC-32 validation, and atomic shard-plus-manifest commit/rollback
  recovery behavior.

## ABI, platform, and artifact handoff

- C-ABI v1 remains defined by `RORN_ABI_VERSION 1` and `rorn_abi.h`; Wasm/WIT
  bindings and the zero-third-party host bridge stay ABI-compatible.
- Android release handoff covers `arm64-v8a`, `armeabi-v7a`, `x86`, and
  `x86_64`, with matching target matrix and ABI verification evidence.
- Desktop and `wasm32-unknown-unknown` targets remain checked by the matrix
  and existing offline target gates.
- The signed-off artifact set, checksum, source manifest, ABI baseline,
  `.rir`/`.rshard` policies, and this handoff record must accompany the release.
