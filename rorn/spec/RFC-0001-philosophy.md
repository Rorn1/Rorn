# RFC-0001: Rorn Design Philosophy

- **RFC Number:** 0001
- **Status:** Frozen (`v0.1.0-freeze`)
- **Language:** Rorn (`.ror`)
- **IR / Shard Formats:** `.rir` / `.rshard`

---

## 1. Abstract

Rorn is a compact, local-first systems and AI programming language designed for small artifacts, predictable memory behavior, universal C-ABI interoperability, and incremental (growable) model artifacts that do not require rewriting monolithic weight files when capacity expands.

---

## 2. Core Design Pillars

### Pillar 1 — Compact Syntax & Dense Representation
Rorn uses ultra-compact keywords and short primitive type tokens to minimize source noise and token count:

| Construct | Rorn Token | Meaning |
|-----------|------------|---------|
| Function  | `f`        | Function declaration |
| Variable  | `v`        | Immutable-by-default/scoped variable binding |
| Return    | `r`        | Return statement |
| Integer   | `i`        | Signed 64-bit integer |
| Float     | `f64`      | 64-bit IEEE-754 floating-point |
| String    | `s`        | UTF-8 byte sequence |
| Boolean   | `b`        | Boolean (`0` / `1`) |
| Tensor    | `t`        | Strided numeric tensor handle |

Compact source lowers directly into `.rir` binary IR using:
- Fixed 8-byte header (`RORI` magic, `u16` version, `u16` flags).
- Unsigned LEB128 varints (ZigZag-encoded for signed `i64` literals).
- Deduplicated UTF-8 symbol table so repeated identifiers occupy 1 byte index instead of repeated strings.

### Pillar 2 — Local-First, Offline-Capable Builds
- Compilers, verifiers, and runtimes MUST operate without internet access, cloud API keys, or `.env` configuration.
- Zero runtime asset downloads are allowed in core tooling (`rorc`, freeze checks, or C-ABI runtime).
- All schemas, specs, and tests live directly inside the repository for deterministic offline verification.

### Pillar 3 — Universal C-ABI & Wasm Interop
- Rather than locking users into a single VM, Rorn defines a minimal C-ABI v1 boundary (`spec/abi.md`) using only fixed-width integer types, opaque handles, explicit byte lengths, and integer status codes.
- Any runtime that can load C shared libraries or WebAssembly modules (C, Rust, Python, JS/TS, Kotlin/JNI, Swift) can embed or extend Rorn with zero custom RPC daemons.
- Portable C99/C11 emission guarantees bootstrapability on any target with a standard C compiler (`<stdio.h>`).

### Pillar 4 — Appendable, Growable AI Shards
Traditional model weights often assume a single fixed-size archive whose parameter count is locked at export time. Rorn separates **model topology metadata** from **immutable weight segments**:
- A versioned JSON manifest records an ordered list of `.rshard` files and their SHA-256 digests.
- Growing a model appends new `.rshard` files (new layers, adapters, experts, or expanded blocks) linked by sequence number and parent manifest digest—never forcing mutation of existing verified shards.
- Loaders map shards via `mmap` at page/alignment boundaries so disk growth never forces loading the entire model into RAM simultaneously.

---

## 3. Non-Goals

1. Implicit global garbage collection across C-ABI boundaries.
2. Hidden network telemetry, crash reporting, or remote model fetches.
3. Magic syntax that obscures allocation, copy, or lifetime boundaries across FFI.
4. Claiming format extensibility removes physical RAM, bandwidth, or compute limits.

---

## 4. Compatibility & Evolution Policy

- All changes to frozen Phase 0 rules require a new RFC (`RFC-0002+`).
- `.rir` readers check `version` before parsing opcodes; unknown flags are rejected unless explicitly marked ignorable in a future spec.
- `.rshard` manifests use semantic schema versioning (`schema_version`) and explicit `quantization` enums so older readers fail safely instead of silently misinterpreting tensor bytes.
