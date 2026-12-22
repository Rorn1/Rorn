#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

WIT="interop/wasm/rorn_contract.wit"
TARGETS="tests/bindings_smoke/binding_targets.json"
DECODER_MANIFEST="tests/rir_decoder_rs/Cargo.toml"
DECODER_SOURCE="tests/rir_decoder_rs/src/lib.rs"
ABI_HEADER="bridge/include/rorn_abi.h"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

TMP_DIR=""
trap 'rm -rf -- "$TMP_DIR"' EXIT

echo '==> Running Rorn Phase 24 Rust `.rir` Decoder & Binding Smoke Gate'

for required in "${WIT}" "${TARGETS}" "${DECODER_MANIFEST}" "${DECODER_SOURCE}" "${ABI_HEADER}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [bindings_smoke]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${TARGETS}" >/dev/null
  python3 - "${TARGETS}" "${WIT}" "${ABI_HEADER}" <<'PY'
import json
import sys

manifest_path, wit_path, abi_path = sys.argv[1:]
with open(manifest_path, "r", encoding="utf-8") as fh:
    manifest = json.load(fh)
with open(wit_path, "r", encoding="utf-8") as fh:
    wit = fh.read()
with open(abi_path, "r", encoding="utf-8") as fh:
    abi = fh.read()

expected_status = {
    "ok": 0,
    "err-rir-truncated": 1,
    "err-shard-crc": 2,
    "err-mem-budget": 3,
    "fallback-native-bridge": 4,
}
if manifest.get("status_code_parity") != expected_status:
    raise SystemExit("ERROR [bindings_smoke]: Status-code parity mismatch")

for enum_name, number in [
    ("RORN_OK", 0),
    ("RORN_ERR_RIR_TRUNCATED", 1),
    ("RORN_ERR_SHARD_CRC", 2),
    ("RORN_ERR_MEM_BUDGET", 3),
    ("RORN_FALLBACK_NATIVE_BRIDGE", 4),
]:
    if "{} = {}".format(enum_name, number) not in abi:
        raise SystemExit(
            "ERROR [bindings_smoke]: C-ABI header missing {} = {}".format(enum_name, number)
        )

expected_wit_names = [
    "ok",
    "err-rir-truncated",
    "err-shard-crc",
    "err-mem-budget",
    "fallback-native-bridge",
]
for name in expected_wit_names:
    if name not in wit:
        raise SystemExit(
            "ERROR [bindings_smoke]: WIT status missing '{}'".format(name)
        )

for function in ("abi-version", "verify-rir", "check-shard-append"):
    if function not in wit:
        raise SystemExit(
            "ERROR [bindings_smoke]: WIT exported function missing '{}'".format(function)
        )

expected_bindings = {"python_ctypes", "js_esm", "kotlin_jni", "swift_interop"}
bindings = manifest.get("bindings")
if not isinstance(bindings, dict) or set(bindings) != expected_bindings:
    raise SystemExit("ERROR [bindings_smoke]: Binding target set mismatch")

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if bindings["kotlin_jni"].get("android_abis") != expected_abis:
    raise SystemExit("ERROR [bindings_smoke]: Kotlin JNI Android ABI list mismatch")
if bindings["kotlin_jni"].get("fallback") is not True:
    raise SystemExit("ERROR [bindings_smoke]: Kotlin JNI fallback must be enabled")
if bindings["kotlin_jni"].get("fallback_policy") != "explicit-primary-error-only":
    raise SystemExit("ERROR [bindings_smoke]: Kotlin JNI fallback policy mismatch")

if manifest.get("offline_only") is not True:
    raise SystemExit("ERROR [bindings_smoke]: offline_only must equal true")

print("    OK [bindings_smoke]: WIT/ABI status parity, bindings, and Android ABIs agree.")
PY
else
  echo "    WARN [bindings_smoke]: python3 not installed; skipped binding_targets.json validation."
fi

if command -v rustc >/dev/null 2>&1; then
  if command -v cargo >/dev/null 2>&1; then
    if cargo test --manifest-path "${DECODER_MANIFEST}" --offline; then
      echo '    OK [bindings_smoke]: Rust `.rir` decoder unit tests passed with cargo --offline.'
    else
      echo 'ERROR [bindings_smoke]: Rust `.rir` decoder cargo test failed.' >&2
      exit 1
    fi
  else
    TMP_DIR="$(mktemp -d)"
    rustc --edition=2021 --test "${DECODER_SOURCE}" -o "${TMP_DIR}/rorn_rir_decoder_tests"
    "${TMP_DIR}/rorn_rir_decoder_tests"
    echo '    OK [bindings_smoke]: Rust `.rir` decoder unit tests passed with rustc --test.'
  fi
else
  echo '    SKIP [bindings_smoke]: rustc unavailable; skipped Rust `.rir` decoder unit tests.'
fi

for token in "24" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [bindings_smoke]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [bindings_smoke]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [bindings_smoke]: Build script and CI workflow reference Phase 24 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [bindings_smoke]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [bindings_smoke]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [bindings_smoke]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [bindings_smoke]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 24 Rust decoder and binding parity gate passed."
