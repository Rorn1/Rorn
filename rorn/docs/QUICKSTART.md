# Rorn Quickstart Guide (`v1.0.0-rc1`)

This guide walks through building, checking, compiling, testing, and embedding Rorn (`.ror`) completely offline inside `rorn/`. No internet access, `.env` files, or third-party crates are required.

## 1. Prerequisites

- **Core compiler & crates:** Rust toolchain (`cargo` and `rustc`, 2021 edition, offline)
- **C syntax / native compilation:** `gcc` or `clang` (C99/C11)
- **JSON & binding syntax checks:** `python3` (stdlib only), `node` (optional, for JS bridge syntax check)
- **Shell:** `bash` (`sh`)

## 2. Run the Unified Verification Suite

From inside `rorn/`:

```bash
cd rorn
chmod +x scripts/build_phase.sh scripts/freeze_check.sh tests/verify_abi.sh tests/e2e/run_e2e.sh

# List supported phases (1..10)
./scripts/build_phase.sh --list

# Run Phases 1 through 10 plus offline Cargo workspace tests (if cargo is installed)
./scripts/build_phase.sh --all

# Run static file/syntax/schema/JSON checks only (no Cargo build required)
./scripts/build_phase.sh --all --check-only

# Run only the Phase 10 v1.0.0-rc1 gate
./scripts/build_phase.sh --phase 10
```

For Phase 0 spec freeze verification independently:

```bash
./scripts/freeze_check.sh
```

## 3. Compile `.ror` Programs with `rorc`

Build the offline CLI binary once:

```bash
cargo build --offline --bin rorc
```

Check syntax, emit compact `.rir` binary IR, strip local variable debug names, and transpile to portable C11:

```bash
# 1. Lex and parse validation
./target/debug/rorc check examples/hello.ror

# 2. Emit compact binary IR (.rir) — default flags=0 (keeps local var names)
./target/debug/rorc build examples/hello.ror -o target/hello.rir

# 3. Emit stripped binary IR (.rir) — flags=1 (omits local var names)
./target/debug/rorc build examples/hello.ror -o target/hello.stripped.rir --strip

# 4. Transpile to standalone C11 (<stdio.h> only) and compile natively
./target/debug/rorc emit-c examples/hello.ror -o target/out.c
gcc -std=c11 -Wall -Wextra -O2 target/out.c -o target/hello
./target/hello
# Output: Hello Rorn
```

Expected byte counts for `examples/hello.ror`:
- Source: `58` bytes
- `.rir` (default): `42` bytes
- `.rir` (`--strip`): `38` bytes
- Emitted C11: `114` bytes

## 4. Run End-to-End Smoke Verification

```bash
./tests/e2e/run_e2e.sh
```

`tests/e2e/run_e2e.sh` checks every entry listed in `tests/e2e/smoke_matrix.txt` for presence, non-zero byte size, and clean `rorc check` results (when `cargo` is installed), and checks `examples/hello.ror` and `selfhost/stage1_check.ror` determinism.

> **Tip:** If any `.ror` file listed in `tests/e2e/smoke_matrix.txt` is missing or `0` bytes, `run_e2e.sh` intentionally exits non-zero to block release promotion.

## 5. Cross-Language Integration (`RORN_ABI_VERSION == 1`)

Build the C-ABI shared library first:

```bash
cargo build --offline --release --manifest-path bridge/Cargo.toml
```

### C / C++ (`bridge/c_abi/rorn_abi.h`)

```bash
gcc -std=c99 -Wall -Wextra -Werror -I bridge/c_abi examples/cross_lang_demo/host.c -L target/release -lrorn_bridge -o target/host_demo
LD_LIBRARY_PATH=target/release ./target/host_demo
```

### Python (`bridge/bindings/python/rorn_ctypes.py`)

Uses Python stdlib `ctypes` only (`RORN_BRIDGE_LIB` env var overrides auto-discovery):

```python
from pathlib import Path
import sys

sys.path.insert(0, "bridge/bindings/python")
from rorn_ctypes import RornBridge

bridge = RornBridge(lib_path="target/release/librorn_bridge.so")
src = Path("examples/hello.ror").read_text(encoding="utf-8")
rir_bytes = bridge.compile_to_rir(src, strip_debug=True)
c_code = bridge.emit_c(src)
```

### JavaScript / WebAssembly (`bridge/bindings/js/rorn_bridge.js`)

Pair with the WIT contract in `bridge/wasm_wit/rorn.wit`:

```js
import { createRornBridge, RORN_ABI_VERSION } from "./bridge/bindings/js/rorn_bridge.js";

const bridge = createRornBridge(wasmInstance);
if (bridge.abiVersion() !== RORN_ABI_VERSION) throw new Error("ABI mismatch");
const rir = bridge.compileToRir('f main() { r 0; }', true);
```

### Kotlin / Android Multi-ABI (`bridge/bindings/kotlin/RornBridge.kt`)

`RornBridge` loads the native library across `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64` (see `runtime/targets/android/abis.md` and `release/matrix/targets_matrix.json`). `arm64-v8a` and `x86_64` artifacts target `16 KB` ELF page alignment (`-Wl,-z,max-page-size=16384`).

### Swift / iOS (`bridge/bindings/swift/RornBridge.swift`)

Expose `bridge/c_abi/rorn_abi.h` via your bridging header / XCFramework module map (`runtime/targets/ios/xcframework_plan.md`):

```swift
try RornBridge.verifyAbiVersion()
let rirData = try RornBridge.compileToRir("f main() { r 0; }", stripDebug: true)
let cSource = try RornBridge.emitC("f main() { r 0; }")
```

## 6. Package a Reproducible Release Archive

```bash
./release/package_release.sh --version 1.0.0-rc1
sha256sum -c dist/rorn-1.0.0-rc1.tar.gz.sha256
```

See `docs/ARCHITECTURE.md` for binary format details and `release/rc1/SECURITY_AUDIT.md` for the `v1.0.0-rc1` hardening audit.
