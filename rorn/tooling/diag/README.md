# Rorn Offline Diagnostics Bundle (`tooling/diag/`)

Collects a minimal, local-only diagnostic snapshot strictly from tracked files inside `rorn/`. Designed for reproducible bug reports and air-gapped release audits.

## Privacy & Offline Guarantees

- **Zero telemetry or analytics:** No background pings, crash uploads, or network calls (`telemetry_allowed: false` in `bundle_spec.json`).
- **Zero PII, secrets, or `.env` reads:** The collector never inspects `.env`, shell environment variables, SSH keys, git credentials, tokens, user home directories, or absolute usernames.
- **Relative in-repo paths only:** Output references repository-relative paths under `rorn/` (`release/ga/ga_manifest.json`, `tests/compat/abi_baseline_v1.txt`, `release/matrix/targets_matrix.json`, `bridge/c_abi/rorn_abi.h`).

## What the Bundle Captures

1. **`bridge/c_abi/rorn_abi.h` snapshot metadata:** Byte count and `RORN_ABI_VERSION` declaration line (without host paths).
2. **`release/ga/ga_manifest.json` integrity:** Presence, byte count, and offline JSON validation (`python3 -m json.tool` if available).
3. **`.ror` / `.rir` size metadata:** Byte counts for `.ror` files inside `examples/`, `stdlib/`, and `selfhost/` (plus any built `.rir` files under `target/`), flagging `0`-byte files transparently.
4. **Included contract artifacts:** Every path listed in `bundle_spec.json::included_artifacts`.

## Usage

Run from inside `rorn/`:

```bash
chmod +x tooling/diag/collect_offline_diag.sh

# Print summary to stdout without writing dist/diag_summary.txt
./tooling/diag/collect_offline_diag.sh --dry-run

# Write local diagnostic summary to dist/diag_summary.txt
./tooling/diag/collect_offline_diag.sh
```

See [`../../release/verify/phase13/checksum_policy.md`](../../release/verify/phase13/checksum_policy.md) for SHA-256 verification rules before attaching any diagnostic or release artifact.
