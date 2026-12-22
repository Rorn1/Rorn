# Rorn Release Artifact Audit (`release/verify/artifact_audit.md`)

Defines reproducible packaging, checksum verification, ABI stability checks, and rollback criteria for every Rorn release artifact generated inside `rorn/dist/`.

## 1. Reproducibility Rules

1. **Offline & deterministic inputs:** Archives are built solely from tracked local directories (`spec/`, `schemas/`, `stdlib/`, `examples/`, `scripts/`) via `./release/package_release.sh --version <X.Y.Z>` with zero network calls or external downloads.
2. **Normalized metadata:** On GNU `tar`, packaging enforces `--sort=name`, `--mtime="UTC 1970-01-01"`, `--owner=0`, `--group=0`, and `--numeric-owner`.
3. **Deterministic compression:** `gzip -n -9` strips embedded filenames and timestamps so repeated builds over identical inputs produce identical SHA-256 digests.
4. **POSIX fallback transparency:** When packaged with non-GNU `tar`, document the host OS and `tar` version because UID/mtime metadata may differ across platforms.

## 2. Checksum Verification Steps

```bash
# Verify archive integrity from rorn/dist/
cd dist
sha256sum -c rorn-<X.Y.Z>.tar.gz.sha256

# macOS alternative
shasum -a 256 -c rorn-<X.Y.Z>.tar.gz.sha256
```

Reproducibility audit check:
1. Build the archive twice in clean invocations (`./release/package_release.sh --version <X.Y.Z>`).
2. Confirm both `.sha256` files match byte-for-byte.
3. Record exact archive byte size and SHA-256 digest in release notes.

## 3. ABI & Binary Symbol Stability Checks

Before releasing native libraries built against `release/matrix/targets_matrix.json`:

1. Run `./tests/verify_abi.sh` to verify `RORN_ABI_VERSION == 1u` matches both `bridge/c_abi/rorn_abi.h` and `bridge/c_abi/src/lib.rs` across all 5 exported symbols:
   - `rorn_abi_version`
   - `rorn_check_src`
   - `rorn_compile_to_rir`
   - `rorn_emit_c`
   - `rorn_free_buf`
2. On Linux/Android ELF outputs (`arm64-v8a`, `x86_64`), verify 16 KB segment alignment (`readelf -l <lib>.so | grep -A1 LOAD` -> `Align 0x4000`) and confirm debug sections are stripped while unwind tables remain intact for `catch_unwind`.
3. Run `./scripts/build_phase.sh --all` and `./tests/e2e/run_e2e.sh` with zero skipped failures on the release host.

## 4. Release Rollback Criteria

Immediately halt promotion or roll back to the previous signed/tagged release if **any** of the following occur:

- SHA-256 checksum mismatch or unexpected non-determinism across clean GNU `tar` + `gzip -n` rebuilds.
- Missing, empty (`0`-byte), or unparseable `.ror` file in `tests/e2e/smoke_matrix.txt`.
- Any C-ABI signature, struct layout (`RornBuf`), enum discriminant (`RornStatus`), or `rorn_free_buf` ownership regression without an explicit `RORN_ABI_VERSION` bump.
- Unexplained `.rshard` header/CRC-32 failure or benchmark/telemetry fabrication (`baseline_contract.json` must leave unmeasured values `null`).
- Leftover legacy `phase*.yml` workflows or `build_phase[0-9]*.sh` scripts bypassing the consolidated runner and CI workflow.
