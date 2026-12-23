# Rorn Standard Library (`stdlib/`)

The `.ror` modules define compiler-checked public contracts and pure helpers.
Host implementations use only Rust `std` and are exposed by
`rorn_runtime::stdlib`; tensor and `.rshard` implementations are exposed by
`rorn_ai::tensor`. The compiler currently has no general extern or host-call
syntax, so the `.ror` contracts do not claim to perform host I/O themselves.
Every `.ror` file in this directory must pass `rorc check`.

## Conventions

- **Offline:** No compile-time or runtime downloads, cloud APIs, telemetry, or
  `.env` requirements.
- **Zero third-party dependencies:** Host operations use Rust `std`; the frozen
  C-ABI v1 header is unchanged.
- **Error conventions:** Host errors are returned explicitly as `Result` or
  `io::Result`; UTF-8 and tensor errors include the offending byte/index context.
- **Filesystem:** Atomic writes use a unique temporary in the destination
  directory, sync it, then rename it where the host filesystem supports atomic
  replacement.
- **Networking:** Connects are explicit, loopback-only, and require non-zero
  connect and I/O timeouts.
- **JSON:** Object keys serialize in sorted order. Invalid UTF-8, duplicate
  object keys, malformed numbers/surrogates, and excessive nesting are rejected.
- **Tensors/shards:** Shape, stride, index, payload-size, quantization-tag, and
  CRC-32 checks run before exposing values or invoking quantized kernels.

## Modules

| Module | Tier | Version | Notes |
| --- | --- | --- | --- |
| `collections.ror` | `experimental` | `0.2.0` | Generic collection contracts; `Vec`, `Map`, `Set`, and sorted snapshots in Rust. |
| `string.ror` | `experimental` | `0.2.0` | UTF-8 validation, character/byte slicing, split/join, and formatting. |
| `fs.ror` | `experimental` | `0.2.0` | Confined lexical paths, local file reads/writes, and atomic replacement. |
| `json.ror` | `experimental` | `0.2.0` | Bounded JSON parser and deterministic serializer. |
| `time.ror` | `experimental` | `0.2.0` | Monotonic clock, deadlines, and duration helpers. |
| `io.ror` | `experimental` | `0.2.0` | Offline console and local file contracts. |
| `net.ror` | `experimental` | `0.2.0` | Explicit-timeout loopback sockets; no implicit network operations. |
| `tensor.ror` | `experimental` | `0.2.0` | Checked tensor views, `RSHD` read/write, and q8_0 quantization in `rorn_ai`. |
| `ffi.ror` | `stable` | `1.0.0` | Frozen C-ABI v1 status and ownership contracts. |

`tests/stdlib/verify_stdlib.sh` compiles and executes the `.ror` smoke fixtures,
checks negative compiler inputs, and runs offline runtime, compiler, and shard
tests.

## Tier Definitions & Deprecation Policy

- **`stable`:** Signature and semantics follow SemVer. Breaking changes require
  a major version bump (see `release/versioning.md`), a documented migration
  path, and at least one minor release deprecation window.
- **`experimental`:** Signatures may evolve in minor `0.x` releases. Production
  embedders should pin a release tag.
- **Deprecation:** Mark deprecated functions with a leading comment
  `// @deprecated since X.Y.Z: use <replacement>` and retain them for at least
  one minor release before removal.
