# Rorn Versioning & Compatibility Policy

Rorn tracks four version surfaces independently so language ergonomics, binary IR, foreign-language bindings, and growable AI checkpoints can evolve without accidental breakage.

## Version Surfaces

| Surface | Current Version | Source of Truth | Compatibility Rule |
| --- | --- | --- | --- |
| Release / `.ror` Language | `0.1.0` | Git tag (`v0.1.0`) & `stdlib/README.md` | SemVer (`MAJOR.MINOR.PATCH`); `0.x` allows controlled additions in `MINOR` while keeping frozen Phase 0/1 keywords (`f`, `v`, `r`) and types (`i`, `f64`, `s`, `b`, `t`). |
| Compact IR (`.rir`) | `1` (`u16` LE) | `compiler/src/ir.rs` (`IR_VERSION`) & `schemas/rir-header.schema.json` | Magic `RORI` + `u16` LE version + `u16` LE flags. Incompatible opcode/header changes MUST bump `IR_VERSION`. Decoders MUST reject unknown versions with `UnsupportedVersion`. |
| C-ABI (`librorn_bridge`) | `1` (`u32`) | `bridge/c_abi/rorn_abi.h` (`RORN_ABI_VERSION`) & `bridge/c_abi/src/lib.rs` | Additive new functions do not break existing callers. Changing struct layout (`RornBuf`), enum discriminants (`RornStatus`), ownership rules (`rorn_free_buf`), or existing signatures requires bumping `RORN_ABI_VERSION`. |
| Core Runtime | `1` (`u32`) | `runtime/core/src/lib.rs` (`RUNTIME_VERSION`) | Bumped on incompatible arena or fallback execution policy changes. |
| AI Shard Format (`.rshard`) | `1` (`u16` LE) | `ai/mmap_loader/src/shard_reader.rs` (`SHARD_VERSION`) & `schemas/shard-manifest.schema.json` | 28-byte `RSHD` header + quant tags (`1=f32`, `2=q8_0`, `3=q4_0`). New quant tags may be added in a backwards-aware reader; header layout changes MUST bump `SHARD_VERSION`. |

## SemVer Rules

- **PATCH (`x.y.Z`):** Bug fixes, security hardening (e.g., parser depth bounds, validation errors), docs, and performance improvements with zero breaking changes to `.ror`, `.rir`, C-ABI, or `.rshard`.
- **MINOR (`x.Y.0`):** Backwards-compatible language syntax additions, new `stdlib` modules or functions, new optional manifest fields, and new C-ABI entry points. Existing `.rir` v1, C-ABI v1, and `.rshard` v1 consumers continue working unchanged.
- **MAJOR (`X.0.0`):** Breaking changes to frozen `.ror` keywords/types, `.rir` wire encoding, `RORN_ABI_VERSION` layout/ownership, or `.rshard` header/manifest schema.

## Deprecation & Migration Rules

1. Deprecated `.ror` stdlib APIs are annotated with `// @deprecated since X.Y.Z: use <replacement>` and retained for at least one minor release.
2. Deprecated C-ABI functions remain exported with stable behavior until the next `RORN_ABI_VERSION` bump.
3. Readers encountering newer `.rir` or `.rshard` versions fail fast with structured error codes instead of silently misinterpreting bytes.

## Compatibility Matrix (v0.1.0)

- `rorc` `0.1.x` emits `.rir` v1 and standalone C11 (`<stdio.h>` only).
- `rorn_bridge` `0.1.x` exposes C-ABI v1 (`rorn_abi_version() == 1`).
- `rorn_ai` `0.1.x` reads/validates `.rshard` v1 headers with optional IEEE CRC-32 (`flag 0x01`) and append-only manifests.
