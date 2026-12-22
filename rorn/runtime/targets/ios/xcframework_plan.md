# iOS / Apple XCFramework Packaging Plan

Rorn ships `librorn_runtime.a` (static library) packaged into a single `RornRuntime.xcframework` supporting physical iOS devices and simulators (Apple Silicon + Intel).

## 1. Target Triples

| Slice | Rust Target Triple | Platform |
|-------|--------------------|----------|
| Device | `aarch64-apple-ios` | iPhone / iPad (`arm64`) |
| Simulator (Apple Silicon) | `aarch64-apple-ios-sim` | macOS ARM64 Simulator |
| Simulator (Intel) | `x86_64-apple-ios` | macOS x86_64 Simulator |

## 2. Offline Build (on macOS with Xcode CLI Tools)

```bash
cargo build --offline --manifest-path runtime/Cargo.toml --release --target aarch64-apple-ios
cargo build --offline --manifest-path runtime/Cargo.toml --release --target aarch64-apple-ios-sim
cargo build --offline --manifest-path runtime/Cargo.toml --release --target x86_64-apple-ios
```

## 3. Combine Simulator Slices (`lipo`)

```bash
mkdir -p target/ios-sim
lipo -create \
  target/aarch64-apple-ios-sim/release/librorn_runtime.a \
  target/x86_64-apple-ios/release/librorn_runtime.a \
  -output target/ios-sim/librorn_runtime.a
```

## 4. Create `RornRuntime.xcframework`

Pair the static library with `bridge/c_abi/rorn_abi.h` and a `module.modulemap` exporting module `RornABI`:

```bash
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/librorn_runtime.a \
  -headers bridge/c_abi \
  -library target/ios-sim/librorn_runtime.a \
  -headers bridge/c_abi \
  -output target/RornRuntime.xcframework
```

## 5. Size & Symbol Hygiene
- Inspect exported symbols with `nm -gU target/aarch64-apple-ios/release/librorn_runtime.a`.
- Strip local debug symbols using `xcrun strip -x` (preserve global ABI symbols).
- Minimum deployment target: set `IPHONEOS_DEPLOYMENT_TARGET=13.0` consistently across Xcode and Rust builds.
