# Rorn Universal C-ABI Bridge Contract (v1)

- **Header:** `bridge/c_abi/rorn_abi.h`
- **ABI Version:** `RORN_ABI_VERSION = 1`
- **Crate Types:** `cdylib` (`.so`/`.dylib`/`.dll`), `staticlib` (`.a`/`.lib`), `rlib` (Rust)
- **Targets:** Linux, Windows, macOS, Android (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`), iOS (`aarch64-apple-ios`), Wasm (`wasm32-unknown-unknown`)

---

## 1. Calling Convention & Symbol Visibility

- All exported symbols use platform C calling convention (`extern "C"`, `cdecl` on x86, System V AMD64 on Linux/macOS, AAPCS64 on ARM64, Windows x64 ABI on Windows).
- Name mangling is disabled (`#[no_mangle]`).
- C++ consumers are supported via `#ifdef __cplusplus extern "C"` guards in `rorn_abi.h`.
- Panic unwinding across FFI is strictly forbidden; every exported entrypoint wraps execution inside `std::panic::catch_unwind` and maps traps to `RORN_ERR_INTERNAL` (`5`).

---

## 2. UTF-8 String & Slice Rules

- Input source strings are passed as `(const char* src, size_t len)` and are **not** required to be NUL-terminated.
- `src` is borrowed strictly for the duration of the call; the bridge never retains `src`.
- `len == 0` with a non-null `src` is treated as an empty string `""`.
- `src == NULL` returns `RORN_ERR_NULL` (`1`).
- Lengths exceeding `isize::MAX` are rejected safely with `RORN_ERR_NULL` (`1`).
- Invalid UTF-8 byte sequences are rejected with `RORN_ERR_LEX` (`2`).

---

## 3. Buffer Ownership & `rorn_free_buf`

- Output buffers are returned via `RornBuf { uint8_t* ptr; size_t len; size_t cap; }`.
- Every function accepting `RornBuf* out_buf`:
  1. Returns `RORN_ERR_NULL` immediately if `out_buf == NULL`.
  2. Writes an empty buffer `{ NULL, 0, 0 }` to `*out_buf` before attempting lex/parse so error paths never leave uninitialized memory.
  3. On `RORN_OK`, transfers ownership of the heap-allocated bytes to the caller.
- Callers **MUST** release owned buffers using `rorn_free_buf(buf)` and MUST **NOT** pass `buf.ptr` to host `free()`/`delete`.
- `rorn_free_buf` is a safe no-op when `buf.ptr == NULL` or `buf.cap == 0`. Hosts should zero their local `RornBuf` after freeing to avoid accidental double-free.

---

## 4. Status Codes

| Enum | Value | Meaning |
|------|-------|---------|
| `RORN_OK` | `0` | Success |
| `RORN_ERR_NULL` | `1` | Null input/output pointer or invalid slice length |
| `RORN_ERR_LEX` | `2` | Invalid UTF-8 or lexer error |
| `RORN_ERR_PARSE` | `3` | Parser syntax or type annotation error |
| `RORN_ERR_IO` | `4` | Reserved for I/O failures in bridge extensions |
| `RORN_ERR_INTERNAL` | `5` | Caught panic or unclassified internal failure |

---

## 5. ABI Versioning Rules

1. Call `rorn_abi_version()` immediately after loading the library.
2. Abort binding initialization if the returned value differs from `RORN_ABI_VERSION` (`1`).
3. New functions may be appended within `v1`; existing enum values, `RornBuf` field order, and function signatures are immutable within `v1`.
4. Any breaking layout or ownership change MUST increment `RORN_ABI_VERSION`.
