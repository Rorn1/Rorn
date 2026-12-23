# Rorn Local Offline Package Registry (`registry_local/`)

This directory provides a local-only, air-gapped module index for the self-contained Rorn repository (`rorn/`). It requires zero internet access, zero remote registry servers, and zero external downloads.

## Rules & Guarantees

1. **Pinned versions only:** Every module entry in `index.json` MUST declare an exact semantic version string (e.g., `"1.0.0"`). Floating tags (`latest`, `main`), wildcards (`*`), and version ranges (`^`, `~`) are forbidden.
2. **Relative in-repo paths only:** Every `path` entry MUST resolve strictly inside `rorn/` using clean relative POSIX paths with no `..` traversal segments and no absolute filesystem paths.
3. **Zero network fetches:** Tooling and verification scripts read `registry_local/index.json` directly from disk. External URLs (`http://`, `https://`, `git://`) are disallowed in package metadata.
4. **Offline dependency closure:** All core modules depend solely on Rust `std`/`core` or sibling local workspace crates. Third-party crate dependencies remain `0`.
5. **Explicit stability labels:** Modules carry an explicit stability tier (`"ga"`, `"experimental"`, or `"internal"`). Only `"ga"` modules are cleared for stable `v1.0.0` API guarantees.
6. **Checksum discipline:** When publishing release tarballs into `dist/`, verify integrity using SHA-256 checksums (`release/package_release.sh` + `sha256sum -c`).
7. **Locked module resolution:** `rorn.lock.json` pins exact package versions, relative source paths, and SHA-256 hashes. `rorc` requires a matching entry in `index.json` and verifies the source digest before loading; it never fetches packages from the network.

## Validation

Run offline JSON validation from inside `rorn/`:

```bash
python3 -m json.tool registry_local/index.json >/dev/null
python3 -m json.tool registry_local/rorn.lock.json >/dev/null
```

Run the offline module/lock gate:

```bash
./scripts/build_phase.sh --phase 35
```

See [`../release/ga/NOTES.md`](../release/ga/NOTES.md) for the `v1.0.0` GA overview and [`../docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) for crate boundaries.
