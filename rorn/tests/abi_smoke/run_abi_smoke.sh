#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

EXPECTED_FILE="tests/abi_smoke/expected_abis.txt"
MATRIX_FILE="release/matrix/targets_matrix.json"
ABI_HEADER="bridge/c_abi/rorn_abi.h"

echo "==> Running Rorn Phase 14 Multi-ABI Smoke Harness"

for required in "${EXPECTED_FILE}" "${MATRIX_FILE}" "${ABI_HEADER}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [abi_smoke]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${MATRIX_FILE}" >/dev/null
  echo "    OK [abi_smoke]: ${MATRIX_FILE} is valid JSON (python3)."
elif command -v node >/dev/null 2>&1; then
  node -e "const fs = require('fs'); JSON.parse(fs.readFileSync('${MATRIX_FILE}', 'utf8'));"
  echo "    OK [abi_smoke]: ${MATRIX_FILE} is valid JSON (node)."
fi

checked_abis=0
missing_abis=0
while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  abi="$(printf '%s' "${raw_line}" | sed 's/#.*$//' | xargs)"
  if [[ -z "${abi}" ]]; then
    continue
  fi
  checked_abis=$((checked_abis + 1))
  if ! grep -Fq "\"${abi}\"" "${MATRIX_FILE}"; then
    echo "ERROR [abi_smoke]: Expected ABI/target '${abi}' missing from ${MATRIX_FILE}" >&2
    missing_abis=$((missing_abis + 1))
  fi
done < "${EXPECTED_FILE}"

if [[ "${checked_abis}" -eq 0 ]]; then
  echo "ERROR [abi_smoke]: ${EXPECTED_FILE} listed zero ABIs/targets." >&2
  exit 1
fi
if [[ "${missing_abis}" -ne 0 ]]; then
  echo "ERROR [abi_smoke]: ${missing_abis} required ABI(s)/target(s) missing from ${MATRIX_FILE}." >&2
  exit 1
fi
echo "    OK [abi_smoke]: All ${checked_abis} required ABIs/targets documented in ${MATRIX_FILE}."

FROZEN_SYMBOLS=(
  "rorn_abi_version"
  "rorn_check_src"
  "rorn_compile_to_rir"
  "rorn_emit_c"
  "rorn_free_buf"
)

missing_syms=0
for sym in "${FROZEN_SYMBOLS[@]}"; do
  if ! grep -Eq "\\b${sym}[[:space:]]*\\(" "${ABI_HEADER}"; then
    echo "ERROR [abi_smoke]: Frozen C-ABI v1 symbol '${sym}' missing from ${ABI_HEADER}" >&2
    missing_syms=$((missing_syms + 1))
  fi
done
if [[ "${missing_syms}" -ne 0 ]]; then
  echo "ERROR [abi_smoke]: ${missing_syms} frozen C-ABI v1 symbol(s) missing from ${ABI_HEADER}." >&2
  exit 1
fi
echo "    OK [abi_smoke]: All ${#FROZEN_SYMBOLS[@]} frozen C-ABI v1 symbols declared in ${ABI_HEADER}."

echo "    [abi_smoke]: Checking locally installed Rust cross-compilation targets..."
if command -v rustup >/dev/null 2>&1; then
  installed="$(rustup target list --installed 2>/dev/null || true)"
  for triple in \
    "aarch64-linux-android" \
    "armv7-linux-androideabi" \
    "i686-linux-android" \
    "x86_64-linux-android" \
    "x86_64-unknown-linux-gnu" \
    "x86_64-pc-windows-msvc" \
    "aarch64-apple-darwin" \
    "wasm32-unknown-unknown"; do
    if printf '%s\n' "${installed}" | grep -Fxq "${triple}"; then
      echo "      INSTALLED: ${triple}"
    else
      echo "      MISSING:   ${triple} (optional on this host)"
    fi
  done
else
  echo "    SKIP [abi_smoke]: rustup not installed on this offline host; target installation probe skipped."
fi

echo "==> Rorn Phase 14 Multi-ABI smoke harness passed."
