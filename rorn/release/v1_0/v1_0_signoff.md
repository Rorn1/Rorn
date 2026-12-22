# Rorn v1.0.0 Production Cutover Sign-Off

Rorn v1.0.0 is production-cutover ready only when every gate below passes on an
offline host and the resulting evidence is reproducible:

## Consolidated release surface

- Phases 0–28 are represented through
  `.github/workflows/rorn-ci.yml` and `scripts/build_phase.sh`.
- There are no `phase28.yml`, `build_phase28.sh`, or legacy
  `phase[0-9]*.yml` / `build_phase[0-9]*.sh` files.
- `.env` requirements and committed `.env` files are prohibited.
- No external crate, registry, network, telemetry, or runtime download may be
  required.

## Rust toolchain and C-ABI handoff

- `bridge/ffi_rs/Cargo.toml`, `tests/rir_decoder_rs/Cargo.toml`, and
  `tests/shard_engine_rs/Cargo.toml` build and test with Rust `std`/`core`
  only.
- The offline cutover host passes `cargo check --offline` for all three crates.
- `bridge/include/rorn_abi.h`, the Rust FFI implementation, WIT, Python
  `ctypes`, JavaScript ESM, Kotlin JNI, and Swift status codes remain aligned.
- Android fallback routing is explicit for `arm64-v8a`, `armeabi-v7a`, `x86`,
  and `x86_64`; malformed input and memory-budget failures never trigger hidden
  fallback success.

## Bytecode and shard invariants

- Every `.rir` payload uses the `RORI` header contract, deterministic
  deduplicated symbol ordering, bounded LEB128 varints, and byte-identical
  re-encoding. Truncated headers, bad magic, unsupported versions/flags,
  truncated varints, overflow, and out-of-range indices are rejected.
- Every `.rshard` payload uses the `RSHD` contract. Append operations are
  immutable and append-only, duplicate IDs are rejected, corrupt payload CRC
  or framing rolls back to the prior manifest, and deterministic compaction
  preserves the total parameter delta.
- The minimal stack VM rejects underflow, instruction bounds faults, and
  memory-budget overflow.

## Final cutover record

The versioned record is `cutover_manifest.json`. Release publication requires
the cutover gate to pass, the release archive to be checksummed, and the
`v1.0.0` tag to identify the exact locked commit.
