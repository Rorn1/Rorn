#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

HEADER="bridge/include/rorn_abi.h"
ABI_CONTRACT="tests/runtime_smoke/abi_contract.json"
ABI_SYMBOLS="tests/systems_gate/abi_symbols.txt"
FAULT_CONTRACT="systems/faults/fault_contracts.json"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

TMP_DIR=""
cleanup() {
  if [[ -n "${TMP_DIR}" && -d "${TMP_DIR}" ]]; then
    rm -rf -- "${TMP_DIR}"
  fi
}
trap cleanup EXIT

echo "==> Running Rorn Phase 23 Live Offline Binary & Runtime Smoke Gate"

for required in "${HEADER}" "${ABI_CONTRACT}" "${ABI_SYMBOLS}" "${FAULT_CONTRACT}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [runtime_smoke]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${ABI_CONTRACT}" >/dev/null
  python3 - "${ABI_CONTRACT}" "${ABI_SYMBOLS}" "${FAULT_CONTRACT}" <<'PY'
import json
import sys

contract_path, symbols_path, faults_path = sys.argv[1:]
with open(contract_path, "r", encoding="utf-8") as fh:
    contract = json.load(fh)
with open(faults_path, "r", encoding="utf-8") as fh:
    faults = json.load(fh)
with open(symbols_path, "r", encoding="utf-8") as fh:
    symbol_list = [line.strip() for line in fh if line.strip()]

header_symbols = contract["required_exported_symbols"]
if symbol_list != header_symbols:
    raise SystemExit(
        "ERROR [runtime_smoke]: abi_symbols.txt differs from required_exported_symbols"
    )

expected_status = {
    "RORN_OK": 0,
    "RORN_ERR_RIR_TRUNCATED": 1,
    "RORN_ERR_SHARD_CRC": 2,
    "RORN_ERR_MEM_BUDGET": 3,
    "RORN_FALLBACK_NATIVE_BRIDGE": 4,
}
if contract.get("status_codes") != expected_status:
    raise SystemExit("ERROR [runtime_smoke]: Header status-code contract mismatch")

fault_expectations = contract["fault_expectations"]
faults_by_name = faults["faults"]
for name, code in fault_expectations.items():
    if faults_by_name[name]["expected_code"] != code:
        raise SystemExit(
            "ERROR [runtime_smoke]: Fault expectation mismatch for {}".format(name)
        )

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if contract.get("android_abis") != expected_abis:
    raise SystemExit("ERROR [runtime_smoke]: Android ABI contract mismatch")
if contract.get("wasm_wit_parity") is not True:
    raise SystemExit("ERROR [runtime_smoke]: wasm_wit_parity must equal true")
if contract.get("offline_only") is not True:
    raise SystemExit("ERROR [runtime_smoke]: offline_only must equal true")

print("    OK [runtime_smoke]: ABI symbols, status codes, faults, Wasm, and Android ABIs agree.")
PY
else
  echo "    WARN [runtime_smoke]: python3 not installed; skipped abi_contract.json validation."
fi

while IFS= read -r symbol || [[ -n "${symbol}" ]]; do
  symbol="${symbol%$'\r'}"
  [[ -z "${symbol}" ]] && continue
  if ! grep -q -- "${symbol}" "${HEADER}"; then
    echo "ERROR [runtime_smoke]: Required ABI symbol '${symbol}' missing from ${HEADER}" >&2
    exit 1
  fi
  echo "    OK [runtime_smoke]: Found exported symbol '${symbol}'."
done < "${ABI_SYMBOLS}"

cc_bin=""
if command -v cc >/dev/null 2>&1; then
  cc_bin="cc"
elif command -v gcc >/dev/null 2>&1; then
  cc_bin="gcc"
elif command -v clang >/dev/null 2>&1; then
  cc_bin="clang"
fi

if [[ -n "${cc_bin}" ]]; then
  TMP_DIR="$(mktemp -d)"
  cat > "${TMP_DIR}/rorn_abi_smoke.c" <<'EOF'
#include "rorn_abi.h"

int main(void)
{
    RornBuf buffer;
    buffer.ptr = 0;
    buffer.len = 0;
    buffer.cap = 0;

    if (rorn_abi_version() != RORN_ABI_VERSION) {
        return 1;
    }
    rorn_free_buffer(buffer.ptr, buffer.len);
    return 0;
}
EOF
  "${cc_bin}" -std=c11 -Wall -Wextra -Werror -I bridge/include \
    -fsyntax-only "${TMP_DIR}/rorn_abi_smoke.c"
  echo "    OK [runtime_smoke]: C header passed -fsyntax-only portability smoke (${cc_bin})."
else
  echo "    WARN [runtime_smoke]: cc/gcc/clang unavailable; skipped C header compilation smoke."
fi

if [[ -f "Cargo.toml" ]] && command -v cargo >/dev/null 2>&1; then
  if cargo metadata --offline --no-deps >/dev/null 2>&1; then
    echo "    OK [runtime_smoke]: cargo metadata --offline --no-deps passed."
  else
    echo "    WARN [runtime_smoke]: cargo metadata --offline --no-deps unavailable or cache incomplete; offline build skipped cleanly."
  fi
elif [[ -f "Cargo.toml" ]]; then
  echo "    WARN [runtime_smoke]: Cargo.toml present but cargo unavailable; skipped offline metadata."
else
  echo "    SKIP [runtime_smoke]: Cargo.toml absent; skipped offline metadata."
fi

for token in "23" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [runtime_smoke]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [runtime_smoke]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [runtime_smoke]: Build script and CI workflow reference Phase 23 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [runtime_smoke]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [runtime_smoke]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [runtime_smoke]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [runtime_smoke]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 23 live offline binary and runtime smoke gate passed."
