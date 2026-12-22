# Rorn WebAssembly & WIT Bridge (`wasm32-unknown-unknown` / WASI)

- **WIT Package:** `rorn:core@0.1.0` (`bridge/wasm_wit/rorn.wit`)
- **Zero External Dependencies:** Compiles offline with standard Rust `std` only.

---

## 1. Offline Compilation

Install the target once locally (no runtime downloads ever occur):

```bash
# Core browser / Node Wasm module (uses C-ABI exports)
cargo build --offline --manifest-path bridge/Cargo.toml \
  --target wasm32-unknown-unknown --release

# Or WASI preview1 target
cargo build --offline --manifest-path bridge/Cargo.toml \
  --target wasm32-wasip1 --release
```

Output artifact:
- `target/wasm32-unknown-unknown/release/rorn_bridge.wasm`

---

## 2. Linear Memory Calling Convention (JS / Browser / Node)

The `wasm32-unknown-unknown` build exposes the exact C-ABI functions from `bridge/c_abi/rorn_abi.h`:

- `memory` — exported WebAssembly linear memory (`WebAssembly.Memory`)
- `rorn_abi_version() -> u32`
- `rorn_check_src(src_ptr: i32, src_len: i32) -> i32`
- `rorn_compile_to_rir(src_ptr: i32, src_len: i32, strip_debug: i32, out_buf_ptr: i32) -> i32`
- `rorn_emit_c(src_ptr: i32, src_len: i32, out_buf_ptr: i32) -> i32`
- `rorn_free_buf(ptr: i32, len: i32, cap: i32)` (ABI-flattened `RornBuf` struct)

### Safe Memory Rules
1. Encode UTF-8 input strings with `TextEncoder` and copy bytes into a host-managed scratch region (or exported allocator region) inside `memory.buffer`.
2. **Always** re-create `new Uint8Array(memory.buffer)` / `new DataView(memory.buffer)` after any Wasm function call because `memory.grow()` detaches old `ArrayBuffer` views.
3. Reserve a 12-byte `out_buf` slot (`ptr: u32, len: u32, cap: u32` on `wasm32`, 4-byte aligned) to receive `RornBuf`.
4. Read `[ptr .. ptr + len]` into a fresh JS `Uint8Array` copy (`.slice()`) or decode with `TextDecoder`.
5. Call `rorn_free_buf(ptr, len, cap)` inside a `finally` block to guarantee zero leaks inside Wasm linear memory.

---

## 3. WIT Component Mapping

| WIT Export (`rorn:core@0.1.0`) | Underlying C-ABI Symbol | Notes |
|--------------------------------|-------------------------|-------|
| `check-src(src: string) -> status` | `rorn_check_src` | Returns `status::ok` (`0`) on valid `.ror` syntax |
| `compile-to-rir(src: string, strip-debug: bool) -> result<list<u8>, status>` | `rorn_compile_to_rir` | Copies `.rir` bytes, then calls `rorn_free_buf` |
| `emit-c(src: string) -> result<string, status>` | `rorn_emit_c` | Decodes UTF-8 C99 source, then calls `rorn_free_buf` |

Use `bridge/bindings/js/rorn_bridge.js` for zero-dependency ES module integration in browsers and Node.js.
