# Rorn `1.0.x` LTS Maintenance & Compatibility Policy

This policy governs post-GA maintenance for the Rorn `1.0.x` Long-Term Support (LTS) line inside `rorn/`. All backports, checks, and tags remain strictly offline-capable with zero third-party crate dependencies.

## 1. Maintenance Window & Scope

- **Active branch line:** `1.0.x` (baseline GA release: `v1.0.0`).
- **Accepted changes on `1.0.x`:**
  - Security fixes (memory safety, integer/varint overflow, FFI bounds checks, CRC-32 validation).
  - Correctness bug fixes that preserve documented `v1.0.0` behavior.
  - Documentation clarifications, compatibility test vectors, and offline CI hardening.
- **Rejected changes on `1.0.x` (defer to `1.1+` or `2.0`):**
  - Breaking syntax changes, removed flags, new external dependencies, or behavior changes that break existing `.ror`, `.rir`, C-ABI, or `.rshard` consumers.

## 2. Strict No-Breaking-Change Guarantees

Every `1.0.x` patch release (`v1.0.1`, `v1.0.2`, ...) MUST preserve backward compatibility across all four frozen contracts:

1. **`.ror` Syntax (`spec/grammar.ebnf`):** Compact keywords (`f`, `v`, `r`), short types (`i`, `f64`, `s`, `b`, `t`), and valid `v1.0.0` programs must continue to lex, parse, and emit equivalent output without source edits.
2. **`.rir` v1 Binary IR (`spec/ir-format.md`):** The 8-byte header (`RORI` magic `0x52 0x4F 0x52 0x49`, `version = 1`, `flags = 0 | 1`), LEB128/ZigZag encodings, deduplicated symbol table layout, and opcodes `0x01..0x0A` remain immutable. Any incompatible change requires a version bump (`version >= 2`) rather than mutating v1 semantics.
3. **C-ABI v1 Header (`bridge/c_abi/rorn_abi.h`):** `RORN_ABI_VERSION` remains `1u`. All five exported symbols (`rorn_abi_version`, `rorn_check_src`, `rorn_compile_to_rir`, `rorn_emit_c`, `rorn_free_buf`), all `RornStatus` enum discriminants (`RORN_OK`..`RORN_ERR_INTERNAL`), the `RornBuf` struct layout, and the single-free ownership contract MUST remain unchanged. Guarded automatically by `tests/compat/check_lts_compat.sh`.
4. **`.rshard` v1 & Manifest (`ai/spec/shard_protocol.md`):** The 28-byte `RSHD` header, quantization tags (`1=f32`, `2=q8_0`, `3=q4_0`), IEEE CRC-32 (`0xEDB88320`) rules, and existing `manifest.json` keys (`total_params`, shard entries, atomic rename protocol) remain backward compatible. Readers must continue loading `v1.0.0` shards cleanly; additive optional fields may only be introduced if ignored safely by existing readers.

## 3. Offline Backport & Patch-Release Workflow

1. **Isolate & reproduce offline:** Write a minimal failing test inside `rorn/` reproducing the defect without network access or external crates.
2. **Apply minimal patch:** Keep diffs narrow; never reformat unrelated files or introduce new `phase*.yml` / `build_phase[0-9]*.sh` files.
3. **Verify compatibility gates:** Run `tests/compat/check_lts_compat.sh` and `scripts/build_phase.sh --all` (plus `cargo test --workspace --offline` on a Rust-equipped host).
4. **Update metadata & checksums:** Record the patch in release notes/changelog, rebuild the reproducible tarball via `./release/package_release.sh --version 1.0.<N>`, and verify `sha256sum -c dist/rorn-1.0.<N>.tar.gz.sha256`.
5. **Tag and publish:** Use annotated semantic patch tags (`v1.0.1`, `v1.0.2`, ...) on the LTS commit and attach the archive and `.sha256` file.

See [`backport_checklist.md`](backport_checklist.md) for the mandatory pre-merge gate and [`../../tests/compat/abi_baseline_v1.txt`](../../tests/compat/abi_baseline_v1.txt) for frozen C-ABI symbols.
