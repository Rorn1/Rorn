# Rorn Architecture (`v1.0.0-rc1`)

Rorn (`.ror`) is a self-contained, local-first programming language implemented as a zero-dependency Rust workspace (`std`/`core` only, resolver `"2"`). Every stage—from parsing `.ror` source files to loading quantized, append-only AI weight shards—lives inside `rorn/` and operates 100% offline with zero external crates, cloud APIs, or runtime downloads.

## 1. End-to-End Pipeline

```text
  .ror source
      │
      ▼
  [1] compiler/ (rorn_compiler) + tooling/rorc/ (rorc CLI)
      ├── lexer.rs     → Token stream (line/col diagnostics, compact keywords: f, v, r)
      ├── parser.rs    → AST (ast.rs; types: i, f64, s, b, t)
      ├── ir.rs        → Compact binary IR (.rir)
      └── codegen_c.rs → Portable C11 (<stdio.h> only)
      │
      ├──────────────────────────────────────────┐
      ▼                                          ▼
  [2] .rir Binary IR (v1)                   [3] bridge/ (rorn_bridge)
      ├── 8-byte header ("RORI", u16 ver,        ├── C-ABI v1 header (rorn_abi.h)
      │   u16 flags: 0=default, 1=stripped)      ├── Panic-safe shim (catch_unwind)
      ├── Deduplicated UTF-8 symbol table        ├── Wasm / WIT interface (rorn.wit)
      └── LEB128 + ZigZag instruction stream     └── Bindings: Python, JS/Wasm,
                                                     Kotlin/JNI, Swift/iOS
                                                 │
                                                 ▼
                                            [4] runtime/ (rorn_runtime)
                                                ├── Arena allocator (arena.rs)
                                                ├── Safe fallback (fallback.rs)
                                                ├── Android multi-ABI JNI entry
                                                │   (arm64-v8a, armeabi-v7a, x86, x86_64)
                                                └── iOS, Desktop, Wasm target plans
                                                 │
                                                 ▼
                                            [5] ai/ (rorn_ai)
                                                ├── Appendable .rshard v1 ("RSHD",
                                                │   28-byte header + IEEE CRC-32)
                                                ├── Atomic manifest.json registry
                                                │   (no pre-locked param count)
                                                ├── Read-only paged shard reader
                                                │   (mmap_loader/)
                                                └── Scalar baseline + SIMD/GPU plan
                                                    (kernels/, kernels_native/)
```

## 2. Workspace Crates (`rorn/Cargo.toml`)

| Crate Path | Package Role | External Dependencies |
|---|---|---|
| `compiler/` | Lexer, AST, recursive-descent parser, `.rir` encoder/decoder, C11 emitter | None (`std` only) |
| `tooling/rorc/` | CLI (`check`, `build`, `emit-c`, `--strip`) | `rorn_compiler` (path dep) |
| `bridge/` | Stable C-ABI v1 (`RORN_ABI_VERSION = 1`), `RornBuf` ownership contract, panic guard | `rorn_compiler` (path dep) |
| `runtime/` | Minimal arena allocator, fallback runtime, Android JNI trampoline | None (`std`/`core` only) |
| `ai/` | `.rshard` v1 header/CRC-32 reader, growable manifest, quantization stubs (`f32`, `q8_0`, `q4_0`) | None (`std` only) |
| `bench/` | Offline size & memory budget harness (`baseline_contract.json`) | None (`std` only) |

## 3. Binary Formats

### Compact `.rir` v1 (`spec/ir-format.md`)

- **Header (8 bytes, little-endian):** `RORI` magic (`0x52 0x4F 0x52 0x49`), `version = 1` (`u16`), `flags` (`u16`: `0` default, `1` stripped).
- **Symbol table:** `count: varint`, followed by `count` entries of `(byte_len: varint, UTF-8 bytes)`. Repeated string literals and callee names are interned once. Stripped mode drops local variable names and retains numeric slots only.
- **Instruction stream:** 1-byte opcode + unsigned LEB128 varint operands (with ZigZag encoding for signed `i64` literals in `CONST_INT`). Opcodes cover `CONST_INT` (`0x01`), `CONST_STR` (`0x02`), `LOAD_VAR` (`0x03`), `STORE_VAR` (`0x04`), `ADD` (`0x05`), `SUB` (`0x06`), `CALL` (`0x07`), `RET` (`0x08`), `MUL` (`0x09`), and `DIV` (`0x0A`).
- **Measured reference (`examples/hello.ror`):** `58 B` source → `42 B` `.rir` (default) / `38 B` `.rir` (`--strip`) / `114 B` emitted C11.

### Appendable `.rshard` v1 (`ai/spec/shard_protocol.md`)

- **Header (28 bytes, little-endian):** `RSHD` magic (`0x52 0x53 0x48 0x44`), `version = 1` (`u16`), `quant_tag` (`1=f32`, `2=q8_0`, `3=q4_0`), `flags` (bit `0` enables CRC-32), `param_delta` (`u64`), `payload_len` (`u64`), and IEEE CRC-32 (`u32`, reflected polynomial `0xEDB88320`).
- **Block sizes per 32 weights:** `f32` = `128 B`, `q8_0` = `36 B` (`f32` 4 B scale + `32 × i8`), `q4_0` = `18 B` (`f16` 2 B scale + `32 × 4-bit`).
- **Atomic commits:** New shards are written to `.tmp`, `fsync`'d, and renamed before `manifest.json` is atomically replaced, preserving prior checkpoints on crash.

## 4. Universal Interop & Multi-ABI Design

All host languages bind to one stable five-symbol C-ABI (`bridge/c_abi/rorn_abi.h`, `RORN_ABI_VERSION == 1u`):

- `rorn_abi_version() -> uint32_t`
- `rorn_check_src(const char* src, size_t len) -> RornStatus`
- `rorn_compile_to_rir(const char* src, size_t len, uint8_t strip_debug, RornBuf* out_buf) -> RornStatus`
- `rorn_emit_c(const char* src, size_t len, RornBuf* out_buf) -> RornStatus`
- `rorn_free_buf(RornBuf buf) -> void`

`RornBuf` transfers heap ownership cleanly across Rust, C, Python (`ctypes`), JavaScript/Wasm (`rorn.wit`), Kotlin/JNI, and Swift/iOS: every non-empty buffer returned by Rorn must be released exactly once by calling `rorn_free_buf`.

## 5. Honest Engineering Constraints

1. **Source compactness ≠ automatic binary shrinkage:** Short keywords (`f`, `v`, `r`) reduce `.ror` source bytes and `.rir` symbol density, but native executable size is dominated by the target C/Rust toolchain, libc linkage, symbol stripping, and optimization flags (`-O2`, LTO, `--strip`).
2. **Growable shards ≠ zero-RAM inference:** Removing a static parameter count ceiling allows incremental disk growth across `.rshard` segments. Lowering peak physical RAM strictly requires quantized weights (`q8_0`/`q4_0`), selective shard activation (`ShardRegistry`), and OS-paged read-only mappings (`mmap_loader`)—currently defaulting to a safe zero-`unsafe` buffered fallback until raw `mmap` / `CreateFileMapping` paths are explicitly enabled.
3. **Apples-to-apples benchmark contract:** Performance and memory claims in `bench/profiles/baseline_contract.json` must remain `null` until measured on identified hardware with equivalent inputs, warm caches, identical precision/accuracy tolerances, and documented binary strip settings.
4. **Native SIMD/GPU kernels are tiered plans:** `ai/kernels_native/` defines NEON/AVX2 and future GPU equivalence tolerances against `quant_stub::dequantize_dot_approx`, with scalar Rust remaining the guaranteed offline baseline.

## 6. Consolidated Governance

- **Single CI workflow:** `.github/workflows/rorn-ci.yml`
- **Single phase build runner:** `scripts/build_phase.sh` (`--phase 1..10`, `--all`, `--check-only`)
- **Release candidate manifest:** `release/rc1/rc1_manifest.json`
