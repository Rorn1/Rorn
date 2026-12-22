# Rorn v1.0.1 Offline Artifact-Lock Policy

Release artifacts must be reproducible from tracked, offline sources inside
`rorn/`. This policy covers the critical C-ABI, Rust crate, WIT, decoder, shard
engine, and v1.0 cutover contracts.

## Deterministic digesting

Every canonical path in `lock_targets.txt` must exist and be a regular file.
The release gate computes one SHA-256 digest per tracked file. The digest
operation must not consult network resources, environment variables, secrets,
or timestamps. If `sha256sum` or `shasum -a 256` is unavailable, Python
`hashlib.sha256` is the offline fallback.

The recorded digest is the exact byte-for-byte content digest of the file.
Text files must use their committed bytes; no generated host paths or local
timestamps may be included in the release lock.

## Offline and dependency constraints

- No `.env` file may be committed or required at runtime.
- No external registry URL, third-party crate dependency, cloud API,
  telemetry service, or runtime download is permitted.
- Rust production and verification surfaces remain `std`/`core` only.
- Release evidence must be reproducible on a host with no network access.

## Consolidated runner and CI

There is exactly one phase runner, `scripts/build_phase.sh`, and exactly one
GitHub Actions workflow, `.github/workflows/rorn-ci.yml`. Phase checks must be
appended to existing functions/jobs; per-phase scripts and workflows are
prohibited.

The clean runner dispatch must include every phase through 29, with `--all`
running each registered phase in ascending order and `--phase 29` running the
artifact lock gate directly.

## Binary and platform invariants

Locked contracts preserve the `RORI` magic and header determinism for `.rir`
bytecode and the `RSHD` framing, checksum, rollback, and compaction invariants
for `.rshard` payloads.

The C-ABI, WIT, Python `ctypes`, JavaScript ESM, Kotlin JNI, and Swift surfaces
must retain matching status codes and buffer-lifetime rules. Android release
handoff must cover `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`, with
explicit fallback-only routing and no hidden success fallback.
