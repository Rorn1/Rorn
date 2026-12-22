# Rorn Phase 31 `.ror` Byte-Budget & Self-Host Policy

Rorn release sources favor compact, predictable artifacts that can be reviewed,
compiled, and bootstrapped entirely offline.

## Source-size budget

- Target compact `.ror` snippets are at most 2.0 KB (2048 bytes).
- The historical 5 KB (5120-byte) source baseline is the warning boundary for
  example and self-host smoke fixtures.
- Phase 31 reports every existing `.ror` fixture under `examples/` and
  `selfhost/`; it warns when one is larger than 5120 bytes but does not fail
  merely because source samples have not yet been populated.
- Size reports are measurements only. They must not be converted into fabricated
  RAM, throughput, or token-reduction claims.

## Offline bootstrap fixtures

`examples/` and `selfhost/` fixtures must remain plain tracked `.ror` sources
with no external imports, network calls, environment reads, generated absolute
paths, or runtime downloads. The canonical self-host seed is
`selfhost/stage1_check.ror`; canonical example smoke sources include
`examples/hello.ror` and `examples/tiny_growable_ai.ror`.

## Deterministic binary invariants

The `.rir` format preserves the `RORI` magic and deterministic header,
deduplicated symbol table, bounded LEB128 varints, and byte-for-byte re-encoding
rules. The `.rshard` format preserves the `RSHD` magic, append/CRC/rollback,
duplicate-ID rejection, and deterministic compaction invariants.

## Cross-platform release readiness

The C-ABI, WIT, Python `ctypes`, JavaScript ESM, Kotlin JNI, and Swift surfaces
must retain matching status codes and documented buffer lifetimes. Android
release artifacts must cover `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`.
Native fallback is permitted only after an explicit primary error; malformed
binary input and memory-budget rejection must never trigger hidden success.

All Phase 31 evidence is consolidated under `.github/workflows/rorn-ci.yml`
and `scripts/build_phase.sh`, without per-phase workflows or runners.
