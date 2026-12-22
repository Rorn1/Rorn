# Android Multi-ABI Packaging Guide

Rorn packages `librorn_runtime.so` for all four standard Android ABIs under `jniLibs/<abi>/librorn_runtime.so`.

## 1. ABI Matrix

| Android ABI | Rust Target Triple | NDK Notes |
|-------------|--------------------|-----------|
| `arm64-v8a` | `aarch64-linux-android` | Primary modern 64-bit devices (16 KB page alignment ready) |
| `armeabi-v7a` | `armv7-linux-androideabi` | Legacy 32-bit ARM devices |
| `x86_64` | `x86_64-linux-android` | Modern Android emulators & Chromebooks |
| `x86` | `i686-linux-android` | Legacy 32-bit emulators |

## 2. Offline Cross-Build Commands

Set `ANDROID_NDK_HOME` to a locally installed NDK and ensure the target std libs are installed locally via `rustup`:

```bash
export API=24
export TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"

# 16 KB ELF page alignment for Android 15+ compatibility on 64-bit targets:
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

cargo build --offline --manifest-path runtime/Cargo.toml --release --target aarch64-linux-android
cargo build --offline --manifest-path runtime/Cargo.toml --release --target x86_64-linux-android

# 32-bit targets (standard 4 KB page alignment):
unset RUSTFLAGS
cargo build --offline --manifest-path runtime/Cargo.toml --release --target armv7-linux-androideabi
cargo build --offline --manifest-path runtime/Cargo.toml --release --target i686-linux-android
```

## 3. Staging Layout (`jniLibs`)

```text
app/src/main/jniLibs/
├── arm64-v8a/librorn_runtime.so
├── armeabi-v7a/librorn_runtime.so
├── x86/librorn_runtime.so
└── x86_64/librorn_runtime.so
```

## 4. Stripping & Size Verification

Strip debug sections before bundling into an APK/AAB, keeping unwind info needed for `catch_unwind`:

```bash
"$TOOLCHAIN/llvm-strip" --strip-unneeded app/src/main/jniLibs/arm64-v8a/librorn_runtime.so
ls -lh app/src/main/jniLibs/*/librorn_runtime.so
readelf -l app/src/main/jniLibs/arm64-v8a/librorn_runtime.so | grep -A1 LOAD
```

Verify 64-bit `LOAD` segments report `Align 0x4000` (16384 bytes) for Android 15+ compliance.
