# Rorn Self-Hosting & Bootstrap Guide (`selfhost/`)

Rorn follows an explicit, deterministic staged bootstrap so compiler trust never depends on hidden binary blobs or unverified self-modification.

## Bootstrap Stages

| Stage | Artifact | Language | Status |
| --- | --- | --- | --- |
| Stage 0 | `rorc` (`tooling/rorc/main.rs` + `compiler/`) | Rust (`std` only, zero third-party crates) | Active reference compiler |
| Stage 1 | `selfhost/stage1_check.ror` | Rorn (`.ror`, Phase 0/1 grammar) | Minimal parseable bootstrap seed / checker stub |

### Honest Scope Boundary

Phase 0/1 `.ror` currently supports functions (`f`), variables (`v`), return (`r`), core types (`i`, `f64`, `s`, `b`, `t`), integer/string literals, arithmetic (`+ - * /`), and calls. It does **not** yet include file I/O primitives, dynamic byte buffers, loops, or branches. Accordingly, `stage1_check.ror` is strictly a **deterministic Stage-1 smoke/checker seed** rather than a full self-hosted lexer/parser. Later grammar revisions expand Stage 1 into a full `.ror` frontend once control flow and byte arrays stabilize.

## Bootstrap Determinism Rules

1. **Offline only:** Building Stage 0 and compiling Stage 1 require zero network access, zero `.env` variables, and zero external crate downloads.
2. **Byte-for-byte reproducibility:** Compiling `stage1_check.ror` twice with the same `rorc` binary and flags (both default and `--strip`) MUST produce identical `.rir` bytes (`cmp -s`).
3. **Magic and header verification:** Every emitted `.rir` artifact MUST begin with the 4-byte ASCII magic `RORI` (`0x52 0x4F 0x52 0x49`) and pass `decode_header_and_symbols`.
4. **No silent feature hiding:** Missing language features or skipped toolchain checks (e.g., when `cargo`/`rorc` is unavailable on a host) MUST be reported explicitly instead of faking a passing self-host build.

## Rollback Policy

- **Immutable Stage-0 anchor:** Never overwrite the last known-good Stage-0 `rorc` binary with an unverified build. Keep Stage-0 built from a tagged commit (e.g., `v0.1.0`).
- **Two-run mismatch abort:** If `selfhost/bootstrap_verify.sh` detects non-identical `.rir` output across runs, fail immediately, preserve the differing artifacts under a temporary directory for inspection, and do not promote any compiler binary.
- **Recovery:** Re-check out the last passing release tag, rebuild Stage-0 `rorc` offline (`cargo build --offline -p rorc`), and re-run `./scripts/build_phase7.sh` plus `./tests/verify_abi.sh` before resuming bootstrap changes.
