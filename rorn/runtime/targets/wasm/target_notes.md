# WebAssembly Target Notes (`wasm32-unknown-unknown` / WASI)

## 1. Build Flags (Offline)

```bash
# Browser / Node.js Wasm module
RUSTFLAGS="-C opt-level=z -C lto=yes" \
  cargo build --offline --release --manifest-path runtime/Cargo.toml \
  --target wasm32-unknown-unknown

# Standalone WASI runtime module
RUSTFLAGS="-C opt-level=z -C lto=yes" \
  cargo build --offline --release --manifest-path runtime/Cargo.toml \
  --target wasm32-wasip1
```

Notes:
- Keep `panic = "unwind"` only when `catch_unwind` is required; for minimal `wasm32-unknown-unknown` builds, `panic = "abort"` substantially reduces `.wasm` size.
- Avoid third-party crates that rely on `std::fs`, `std::net`, or OS clocks when targeting `wasm32-unknown-unknown`.

## 2. Size Inspection

```bash
ls -lh target/wasm32-unknown-unknown/release/rorn_runtime.wasm
gzip -c target/wasm32-unknown-unknown/release/rorn_runtime.wasm | wc -c
```

Optional offline optimizer (if `binaryen` is installed locally):
```bash
wasm-opt -Oz target/wasm32-unknown-unknown/release/rorn_runtime.wasm \
  -o target/rorn_runtime.opt.wasm
```

## 3. Browser & Node Integration Rules
- Serve `.wasm` with MIME type `application/wasm` so `WebAssembly.instantiateStreaming` works cleanly.
- Do **not** hold typed array views across calls that may trigger `memory.grow()`.
- Copy output bytes out of linear memory immediately, then release the allocated buffer via the paired bridge free function.
- Zero external CDN fetches: bundle the `.wasm` artifact and `bridge/bindings/js/rorn_bridge.js` together locally.
