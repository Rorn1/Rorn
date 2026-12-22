#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

FILES=(
  "bridge/ffi_rs/Cargo.toml"
  "bridge/ffi_rs/src/lib.rs"
  "interop/python/rorn_ctypes.py"
  "interop/js/rorn_contract.mjs"
  "interop/android/RornBridge.kt"
  "interop/swift/RornBridge.swift"
  "tests/abi_parity/verify_abi_parity.sh"
  "bridge/include/rorn_abi.h"
  "interop/wasm/rorn_contract.wit"
)

TMP_DIR=""
trap 'if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then rm -rf -- "$TMP_DIR"; fi' EXIT

echo "==> Running Rorn Phase 26 All-in-One C-ABI & Multi-Language Parity Gate"

for required in "${FILES[@]}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [abi_parity]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v cargo >/dev/null 2>&1; then
  if cargo test --manifest-path "${ROOT_DIR}/bridge/ffi_rs/Cargo.toml" --offline; then
    echo "    OK [abi_parity]: rorn_ffi_bridge Rust unit tests passed with cargo --offline."
  else
    echo "ERROR [abi_parity]: rorn_ffi_bridge Rust unit tests failed." >&2
    exit 1
  fi
elif command -v rustc >/dev/null 2>&1; then
  TMP_DIR="$(mktemp -d "${ROOT_DIR}/.abi_parity.XXXXXX")"
  rustc --edition=2021 --test "${ROOT_DIR}/bridge/ffi_rs/src/lib.rs" \
    -o "${TMP_DIR}/rorn_ffi_bridge_tests"
  "${TMP_DIR}/rorn_ffi_bridge_tests"
  echo "    OK [abi_parity]: rorn_ffi_bridge unit tests passed with rustc --test."
else
  echo "    SKIP [abi_parity]: cargo and rustc unavailable; skipped Rust FFI unit tests."
fi

if command -v cargo >/dev/null 2>&1; then
  if cargo build --manifest-path "${ROOT_DIR}/bridge/ffi_rs/Cargo.toml" --offline --release >/dev/null 2>&1; then
    library=""
    for candidate in \
      "${ROOT_DIR}/bridge/ffi_rs/target/release/librorn_ffi_bridge.so" \
      "${ROOT_DIR}/bridge/ffi_rs/target/release/librorn_ffi_bridge.dylib" \
      "${ROOT_DIR}/bridge/ffi_rs/target/release/rorn_ffi_bridge.dll"; do
      if [[ -f "${candidate}" ]]; then
        library="${candidate}"
        break
      fi
    done
    if [[ -n "${library}" ]] && command -v python3 >/dev/null 2>&1; then
      python3 "${ROOT_DIR}/interop/python/rorn_ctypes.py" \
        --self-test --lib "${library}"
    elif command -v python3 >/dev/null 2>&1; then
      python3 "${ROOT_DIR}/interop/python/rorn_ctypes.py" --self-test
      echo "    WARN [abi_parity]: Shared library artifact not found; ran Python constant parity only."
    else
      echo "    WARN [abi_parity]: python3 unavailable; skipped Python live/constant parity."
    fi
  elif command -v python3 >/dev/null 2>&1; then
    python3 "${ROOT_DIR}/interop/python/rorn_ctypes.py" --self-test
    echo "    WARN [abi_parity]: Offline release build unavailable; ran Python constant parity only."
  else
    echo "    WARN [abi_parity]: python3 unavailable; skipped Python parity."
  fi
elif command -v python3 >/dev/null 2>&1; then
  python3 "${ROOT_DIR}/interop/python/rorn_ctypes.py" --self-test
else
  echo "    WARN [abi_parity]: cargo and python3 unavailable; skipped live Python parity."
fi

if command -v python3 >/dev/null 2>&1; then
python3 - "${ROOT_DIR}" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
header = (root / "bridge/include/rorn_abi.h").read_text(encoding="utf-8")
rust = (root / "bridge/ffi_rs/src/lib.rs").read_text(encoding="utf-8")
python = (root / "interop/python/rorn_ctypes.py").read_text(encoding="utf-8")
js = (root / "interop/js/rorn_contract.mjs").read_text(encoding="utf-8")
kotlin = (root / "interop/android/RornBridge.kt").read_text(encoding="utf-8")
swift = (root / "interop/swift/RornBridge.swift").read_text(encoding="utf-8")
wit = (root / "interop/wasm/rorn_contract.wit").read_text(encoding="utf-8")

status = [
    ("RORN_OK", 0, "ok"),
    ("RORN_ERR_RIR_TRUNCATED", 1, "errRirTruncated"),
    ("RORN_ERR_SHARD_CRC", 2, "errShardCrc"),
    ("RORN_ERR_MEM_BUDGET", 3, "errMemBudget"),
    ("RORN_FALLBACK_NATIVE_BRIDGE", 4, "fallbackNativeBridge"),
]

patterns = {
    "header": lambda name, number, swift_name: r"\b{}\s*=\s*{}\b".format(name, number),
    "rust": lambda name, number, swift_name: r"\b{}\s*:\s*i32\s*=\s*{}\b".format(name, number),
    "python": lambda name, number, swift_name: r"['\"]{}\s*['\"]\s*:\s*{}\b".format(name, number),
    "js": lambda name, number, swift_name: r"\b{}\s*:\s*{}\b".format(name, number),
    "kotlin": lambda name, number, swift_name: r"const\s+val\s+{}\s*=\s*{}\b".format(name, number),
    "swift": lambda name, number, swift_name: r"{}\s*:\s*Int32\s*=\s*{}\b".format(name, number),
}
contents = {
    "header": header,
    "rust": rust,
    "python": python,
    "js": js,
    "kotlin": kotlin,
    "swift": swift,
}

for name, number, swift_name in status:
    for language, pattern_builder in patterns.items():
        if not re.search(pattern_builder(name, number, swift_name), contents[language]):
            raise SystemExit(
                "ERROR [abi_parity]: {}={} missing or mismatched in {}".format(
                    name, number, language
                )
            )

for enum_name in (
    "ok",
    "err-rir-truncated",
    "err-shard-crc",
    "err-mem-budget",
    "fallback-native-bridge",
):
    if enum_name not in wit:
        raise SystemExit("ERROR [abi_parity]: WIT status missing {}".format(enum_name))

abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
for abi in abis:
    if abi not in kotlin:
        raise SystemExit("ERROR [abi_parity]: Kotlin JNI ABI missing {}".format(abi))

print("    OK [abi_parity]: C-ABI/Rust/Python/JS/Kotlin/Swift statuses and Android ABIs agree.")
PY
else
  echo "    WARN [abi_parity]: python3 unavailable; skipped cross-language status text scan."
fi

for token in "26" "--all"; do
  if ! grep -nF -- "${token}" "${ROOT_DIR}/scripts/build_phase.sh" >/dev/null 2>&1; then
    echo "ERROR [abi_parity]: scripts/build_phase.sh does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${ROOT_DIR}/.github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    echo "ERROR [abi_parity]: rorn-ci.yml does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [abi_parity]: Build script and CI workflow reference Phase 26 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [abi_parity]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [abi_parity]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [abi_parity]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [abi_parity]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 26 C-ABI and multi-language parity gate passed."
