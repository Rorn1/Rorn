# Rorn Cross-System Matrix Invariants

The Phase 21 matrix defines behavior that must remain identical across the
compiler, ABI bridge, JNI/Android runtime, Wasm/WIT runtime, bindings, shard
engine, and benchmark tooling.

## Compiler and execution parity

- A fixed `.ror` source, fixed IR flags, and fixed target-independent encoder
  options must emit the same `.rir` bytes.
- `.rir` output begins with `RORI`, uses IR version 1, and encodes counts,
  lengths, symbols, slots, and operands with canonical ULEB128 varints.
- Symbol names are inserted once and retain first-insertion order. Stripped
  builds omit variable debug names consistently.
- Invalid headers, unsupported versions or flags, truncated varints, u64
  overflow, invalid UTF-8 symbols, and out-of-range indices must not execute
  partial instructions.

## Shared state and deterministic errors

- ABI calls must not rely on hidden global mutable state. A call receives explicit
  source or buffer inputs and returns one stable C/Wasm status result.
- C-ABI status codes and WIT status enum values remain versioned mappings:
  success, null, lex, parse, I/O, and internal error.
- Any unavailable hardware acceleration, missing NDK target, or unsupported
  intrinsics use a scalar/runtime fallback. The fallback is permitted only after
  feature detection and must not change observable return values or binary semantics.

## C-ABI, buffer, JNI, and binding lifetime

- `rorn_abi.h` is the C-ABI source of truth. JNI and host bindings expose the
  same status values and do not reinterpret ownership rules.
- Buffer pointers and lengths describe one owned allocation. The producer
  communicates ownership explicitly; the consumer releases it only through the
  frozen buffer-release contract.
- Kotlin, Python, JavaScript, and Swift wrappers must perform no network, secret,
  or environment access and must handle null pointers and error statuses without
  hidden fallback success values.

## Shard append and rollback parity

- `.rshard` append operations never rewrite previously committed immutable
  shards. A shard is validated with `RSHD`, protocol version, payload bounds,
  and CRC-32 before publication.
- The manifest is updated only after the shard rename succeeds, and the manifest
  update is written to a temporary file, fsynced, and atomically renamed.
- A crash or validation failure preserves the prior manifest and shard set.
  Duplicate IDs, parameter-count inconsistencies, and checksum mismatch reject
  the append and prevent partial recovery state.

## Android, Wasm, and offline execution

- Android packages cover `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`.
  Target-specific binaries must preserve ABI status and byte semantics.
- Wasm executes behind the explicit WIT boundary with only supplied guest input
  and deterministic outputs; no network, filesystem secret, or telemetry API is
  implicit.
- CI and release verification execute only against local files, local Rust
  toolchains, standard OS tools, and installed offline SDK targets. External
  downloads and third-party crates are forbidden.
