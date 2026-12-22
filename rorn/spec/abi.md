# Rorn C-ABI Specification (v1)

- **Freeze Version:** `v0.1.0-freeze`
- **ABI Version Constant:** `RORN_ABI_VERSION = 1`
- **Calling Convention:** Platform C ABI (`extern "C"`, cdecl on x86, System V AMD64 on Linux/macOS, AAPCS64 on ARM64, Windows x64 ABI on Windows).
- **Name Mangling:** Disabled for all exported/imported ABI symbols; prefix public symbols with `rorn_`.

---

## 1. Primitive & Handle Representation

| Rorn Type | C-ABI Type | Size / Alignment | Notes |
|-----------|------------|------------------|-------|
| `i`       | `int64_t`  | 8 bytes / 8      | Two's complement signed integer |
| `f64`     | `double`   | 8 bytes / 8      | IEEE-754 binary64 |
| `b`       | `uint8_t`  | 1 byte / 1       | `0` = false, `1` = true; callers MUST normalize non-zero to `1` |
| `s`       | `RornStr`  | 16 bytes / 8     | `{ const uint8_t* ptr; size_t len; }`, UTF-8, NOT required to be NUL-terminated |
| `t`       | `RornTensor*` | pointer width | Opaque handle; internals are private to runtime |
| Context   | `RornCtx*` | pointer width    | Opaque execution/allocator context |

### Canonical C Header Excerpt

```c
#include <stddef.h>
#include <stdint.h>

#define RORN_ABI_VERSION 1u

typedef struct RornCtx RornCtx;
typedef struct RornTensor RornTensor;

typedef struct RornStr {
    const uint8_t* ptr;
    size_t len;
} RornStr;

typedef int32_t RornStatus;

typedef struct RornError {
    RornStatus code;
    RornStr message; /* Borrowed until next call on same RornCtx */
} RornError;
```

---

## 2. Error Codes

Functions that can fail return `RornStatus` (`int32_t`). `0` indicates success; negative values indicate failure.

| Constant | Value | Meaning |
|----------|-------|---------|
| `RORN_OK` | `0` | Success |
| `RORN_ERR_INVALID_ARG` | `-1` | Null pointer, bad alignment, or out-of-range argument |
| `RORN_ERR_INVALID_MAGIC` | `-2` | `.rir` or `.rshard` magic header mismatch |
| `RORN_ERR_UNSUPPORTED_VER` | `-3` | Incompatible ABI, IR, or manifest version |
| `RORN_ERR_OUT_OF_MEMORY` | `-4` | Allocator exhausted or KV/RAM budget exceeded |
| `RORN_ERR_IO` | `-5` | File open/read/write/`mmap` failure |
| `RORN_ERR_DIGEST_MISMATCH` | `-6` | SHA-256 verification failed for a `.rshard` |
| `RORN_ERR_BOUNDS` | `-7` | Symbol index, tensor shape, or buffer overflow |
| `RORN_ERR_UTF8` | `-8` | Invalid UTF-8 byte sequence |
| `RORN_ERR_INTERNAL` | `-99` | Unclassified runtime trap (never unwind across ABI) |

Exceptions, panics, or stack unwinding MUST NOT cross the C-ABI boundary.

---

## 3. Ownership & Lifetime Rules

1. **Caller-Owned Inputs:** Pointers and `RornStr` values passed *into* `rorn_*` functions are borrowed for the duration of the call unless a function name explicitly ends in `_take` (transfers ownership to runtime).
2. **Runtime-Allocated Outputs:** Any handle returned via out-parameter (e.g., `RornCtx**`, `RornTensor**`) is owned by the caller and MUST be released via its paired destructor (`rorn_ctx_free`, `rorn_tensor_free`).
3. **Strings:** Returned `RornStr` views inside `RornError` are borrowed and remain valid only until the next fallible call on the same `RornCtx`. Owned strings returned by `rorn_str_alloc` MUST be freed with `rorn_str_free`.
4. **Thread Safety:** A single `RornCtx*` is single-threaded (not re-entrant). Distinct `RornCtx*` instances may run concurrently on separate threads. Read-only `mmap` shards may be shared across contexts via reference counting.
5. **Allocator Symmetry:** Memory allocated by the runtime MUST be freed by the runtime—never pass a runtime pointer to host `free()`.
6. **ABI Handshake:** Hosts SHOULD call `uint32_t rorn_abi_version(void);` at load time and abort if the returned value does not equal `RORN_ABI_VERSION`.

---

## 4. Export & Import Lifecycle Functions

```c
uint32_t   rorn_abi_version(void);
RornStatus rorn_ctx_new(RornCtx** out_ctx);
void       rorn_ctx_free(RornCtx* ctx);
RornError  rorn_ctx_last_error(const RornCtx* ctx);

RornStatus rorn_module_load_rir(RornCtx* ctx, const uint8_t* bytes, size_t len);
RornStatus rorn_model_open_manifest(RornCtx* ctx, RornStr manifest_path);
void       rorn_tensor_free(RornCtx* ctx, RornTensor* tensor);
void       rorn_str_free(RornCtx* ctx, RornStr str);
```

Host-imported callbacks (such as custom logging or allocator hooks) are registered via function pointer structs whose first field is `uint32_t struct_size` for forward compatibility.

---

## 5. Language Binding Rules

| Host Language | Integration Path | Mandatory Rules |
|---------------|------------------|-----------------|
| **C** | `#include "rorn.h"`, link `librorn` | Check `rorn_abi_version()`, inspect every `RornStatus`, pair every `_new`/`_free`. |
| **Rust** | `extern "C"` FFI crate + safe RAII wrapper | Implement `Drop` calling `rorn_*_free`; wrap `RornCtx` as `!Sync` (or `Send` only when documented); catch panics with `std::panic::catch_unwind` in callbacks. |
| **Python** | `ctypes` or `cffi` loading `librorn.so`/`.dylib`/`.dll` | Explicitly declare `argtypes`/`restype`; copy `RornStr` bytes immediately into Python `str`/`bytes` before next context call; release handles in `__del__` and context managers (`with`). |
| **JS / TS** | WebAssembly (`wasm32-unknown-unknown`) or Node N-API addon | Pass UTF-8 via `TextEncoder`/`TextDecoder` across linear memory; expose `dispose()` / `Symbol.dispose` to prevent handle leaks; never retain views after linear memory growth. |
| **Kotlin / JNI** | Thin C JNI shim (`librorn_jni.so`) calling `rorn_*` | Store `RornCtx*` in a `Long` peer handle inside `AutoCloseable`; pin/release `ByteBuffer` or copy UTF-8 with `GetStringUTFChars`/`ReleaseStringUTFChars`; translate negative `RornStatus` to Kotlin exceptions. |
| **Swift** | Modulemap importing `rorn.h` | Wrap `OpaquePointer` handles in `final class` with `deinit` calling `rorn_*_free`; convert `RornStr` using `UnsafeBufferPointer` + `String(decoding:as:UTF8.self)`; map non-zero `RornStatus` to typed Swift `Error`. |
