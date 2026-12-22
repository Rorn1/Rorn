# Rorn Reproducible SHA-256 Checksum Policy (Phase 13)

Defines offline integrity verification for Rorn release tarballs and diagnostic bundles generated under `rorn/dist/`.

## 1. Digest Standard

- **Required algorithm:** SHA-256 (`.sha256` sidecar file per tarball).
- **Format:** Standard GNU coreutils two-space format:
  ```text
  <64-char-lowercase-hex-digest>  <filename>
  ```
- **Deterministic inputs:** Always generate release tarballs via `./release/package_release.sh --version <X.Y.Z>`, which normalizes GNU `tar` metadata (`--sort=name`, `--mtime="UTC 1970-01-01"`, `--owner=0`, `--group=0`, `--numeric-owner`) and compresses with `gzip -n -9`.

## 2. Cross-Platform Verification Commands

### Linux (`sha256sum`)

```bash
cd dist
sha256sum rorn-<X.Y.Z>.tar.gz > rorn-<X.Y.Z>.tar.gz.sha256
sha256sum -c rorn-<X.Y.Z>.tar.gz.sha256
```

### macOS / BSD Fallback (`shasum`)

```bash
cd dist
shasum -a 256 rorn-<X.Y.Z>.tar.gz > rorn-<X.Y.Z>.tar.gz.sha256
shasum -a 256 -c rorn-<X.Y.Z>.tar.gz.sha256
```

### Portable Shell Helper Pattern

```bash
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum -c "rorn-${VERSION}.tar.gz.sha256"
elif command -v shasum >/dev/null 2>&1; then
  shasum -a 256 -c "rorn-${VERSION}.tar.gz.sha256"
else
  echo "ERROR: Neither sha256sum nor shasum is installed." >&2
  exit 1
fi
```

## 3. Pre-Release Gate

Before attaching any tarball to a GitHub release:

1. Rebuild twice cleanly on GNU `tar` + `gzip -n` and confirm both SHA-256 digests match byte-for-byte.
2. Never attach a tarball without its matching `.sha256` file.
3. Never commit temporary `dist/` outputs or diagnostic bundles containing host-specific metadata.
4. For multi-ABI Android (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), desktop, and Wasm builds, generate one SHA-256 entry per shipped binary artifact in the release manifest.
