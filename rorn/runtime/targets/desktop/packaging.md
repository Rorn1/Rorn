# Desktop Packaging Guide (Windows, Linux, macOS)

## 1. Artifact Layout

| Platform | Shared Library | Static Library | CLI Binary |
|----------|----------------|----------------|------------|
| **Linux** | `librorn_runtime.so` | `librorn_runtime.a` | `rorc` |
| **Windows (MSVC)** | `rorn_runtime.dll` (+ `.lib` implib) | `rorn_runtime.lib` | `rorc.exe` |
| **macOS** | `librorn_runtime.dylib` | `librorn_runtime.a` | `rorc` |

Recommended release bundle directory:

```text
dist/<os>-<arch>/
├── bin/rorc(.exe)
├── lib/librorn_runtime.(so|dylib|dll)
├── lib/librorn_runtime.(a|lib)
└── include/rorn_abi.h
```

## 2. Offline Release Builds

```bash
cargo build --offline --release --manifest-path runtime/Cargo.toml
cargo build --offline --release --bin rorc
```

## 3. macOS Universal Binary (`arm64` + `x86_64`)

```bash
cargo build --offline --release --manifest-path runtime/Cargo.toml --target aarch64-apple-darwin
cargo build --offline --release --manifest-path runtime/Cargo.toml --target x86_64-apple-darwin
lipo -create \
  target/aarch64-apple-darwin/release/librorn_runtime.dylib \
  target/x86_64-apple-darwin/release/librorn_runtime.dylib \
  -output target/librorn_runtime.universal.dylib
```

## 4. Symbol Stripping & Size Checks

- **Linux:** `strip --strip-unneeded target/release/librorn_runtime.so && strip target/release/rorc`
- **macOS:** `strip -x target/release/librorn_runtime.dylib && strip target/release/rorc`
- **Windows:** Link with `/DEBUG:NONE` or strip PDB files from release zip; keep `.pdb` separately for offline crash symbolication.
- Verify dynamic dependencies contain only system libc/runtime libraries (`ldd`, `otool -L`, or `dumpbin /DEPENDENTS`).
