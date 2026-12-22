# `.rir` Determinism & Round-Trip Policy

An `.rir` artifact is the deterministic binary IR emitted for one `.ror` source
and one `strip_debug` setting. Repeated compilation of identical source bytes
with the same flag must be byte-for-byte identical.

## Determinism rules

- The 8-byte header is always `RORI` (`52 4F 52 49`) followed by little-endian
  IR version `1` and a 16-bit flags field.
- Flag `0` means normal debug symbols. Flag `1` means stripped debug symbols.
  Unsupported flag values are rejected.
- The symbol table is ordered by first insertion: AST traversal order is
  stable, repeated names retain their first index, and no duplicate entry is
  emitted. Stripped builds emit no variable-name entries.
- Counts, lengths, slot indices, symbol indices, and integer operands use
  unsigned LEB128 encoding (ULEB128), with the shortest canonical byte
  representation.
- Signed instruction integers use the existing ZigZag encoding before ULEB128
  encoding.
- The instruction stream is appended after the symbol table with no timestamps,
  absolute paths, host hashes, nondeterministic maps, or randomized identifiers.
- SHA-256 is computed over the complete `.rir` bytes. The digest must be equal
  for repeated compilations with identical `.ror` input and `strip_debug`.

## Header and payload validation

The decoder must reject:

- a truncated header of fewer than 8 bytes;
- magic bytes other than `RORI`;
- an IR version other than `1`;
- flags outside `{0, 1}`;
- a truncated symbol count or symbol-entry length varint;
- a truncated or unterminated symbol entry;
- ULEB128 continuation beyond 64 bits, including `shift > 63`;
- a tenth varint payload byte above `1` where the u64 boundary is exceeded;
- invalid UTF-8 in a symbol-table entry;
- symbol indices outside the decoded symbol-table range;
- slot indices outside the allocated slot range; and
- symbol counts or lengths that cannot be represented safely by the host.

Invalid input must fail without emitting, renaming, or retaining a partial
artifact.

## Mandatory negative fixtures

`tests/rir_roundtrip/fixtures/` contains the required offline cases:

- `truncated_header.bin.b64`: fewer than 8 header bytes;
- `bad_magic.bin.b64`: an invalid 4-byte magic prefix;
- `varint_overflow.bin.b64`: a non-terminating ULEB128 sequence that exceeds
  the 64-bit decoder boundary.

Fixture checks must report the concrete rejection category and must not require
a network, compiler download, `.env`, crate registry, or external API.

## Unified CI and runner rule

Phase 19 verification is consolidated into `scripts/build_phase.sh`,
`.github/workflows/rorn-ci.yml`, `release/RELEASE_CHECKLIST.md`, and `README.md`.
Do not create `phase19.yml`, `build_phase19.sh`, or any other per-phase workflow
or runner. CI and local release gates must remain one workflow and one unified
build script.
