# Rorn `1.0.x` LTS Backport Checklist

Complete every step in order before merging any patch into the `1.0.x` LTS line or cutting a `v1.0.<N>` tag.

## 1. Reproduce Bug Offline

- [ ] Reproduce the issue strictly inside `rorn/` using local inputs and offline tooling (no network access, no `.env` secrets).
- [ ] Add a focused regression test covering the failure mode (e.g., malformed `.ror`/`.rir`, FFI null/bounds case, `.rshard` header/CRC-32 mismatch, or CLI exit behavior).

## 2. Apply Minimal Fix

- [ ] Limit the patch strictly to the root cause; avoid unrelated refactors or style churn.
- [ ] Confirm `.ror` syntax, `.rir` v1 (`RORI`) format, `rorn_abi.h` v1 (`RORN_ABI_VERSION == 1u`), `RornStatus` values, `RornBuf` layout, and `.rshard` v1 (`RSHD`) manifest fields remain unchanged.
- [ ] Confirm any panic-prone FFI or JNI path stays wrapped in `catch_unwind`.

## 3. Enforce Zero External Dependencies

- [ ] Inspect modified `Cargo.toml` files to confirm zero third-party crates were added (`std`/`core` and local workspace path deps only).
- [ ] Confirm zero runtime downloads, remote URLs, or legacy `phase*.yml` / `build_phase[0-9]*.sh` files were introduced.

## 4. Pass LTS Compatibility Guard

- [ ] Run `./tests/compat/check_lts_compat.sh` and confirm:
  - Every frozen symbol and constant in `tests/compat/abi_baseline_v1.txt` exists in `bridge/c_abi/rorn_abi.h`.
  - `release/ga/ga_manifest.json` is intact and valid JSON.
  - Zero leftover `phase*.yml` workflows or `build_phase[0-9]*.sh` scripts exist.

## 5. Pass Full Unified Verification & Packaging

- [ ] Run `./scripts/build_phase.sh --all` (Phases 1–12 plus offline Cargo tests when `cargo` is installed).
- [ ] On a Rust-equipped host (or GitHub Actions), confirm `cargo test --workspace --offline` and `./tests/e2e/run_e2e.sh` pass cleanly.
- [ ] Rebuild and verify the patch archive SHA-256 digest:
  ```bash
  ./release/package_release.sh --version 1.0.<N>
  sha256sum -c dist/rorn-1.0.<N>.tar.gz.sha256
  ```
- [ ] Tag the verified commit with an annotated patch tag (`git tag -a v1.0.<N> -m "Rorn v1.0.<N> LTS patch"`).
