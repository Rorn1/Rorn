#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

MATRIX="tests/e2e/smoke_matrix.txt"
HEADER="bridge/c_abi/rorn_abi.h"

echo "==> Running Rorn E2E smoke verification"

if [[ ! -s "${MATRIX}" ]]; then
  echo "ERROR: Missing or empty smoke matrix: ${MATRIX}" >&2
  exit 1
fi

if [[ ! -s "${HEADER}" ]]; then
  echo "ERROR: Missing or empty C-ABI header: ${HEADER}" >&2
  exit 1
fi

# Verify C-ABI v1 symbol declarations.
REQUIRED_ABI_SYMBOLS=(
  "rorn_abi_version"
  "rorn_check_src"
  "rorn_compile_to_rir"
  "rorn_emit_c"
  "rorn_free_buf"
)
for sym in "${REQUIRED_ABI_SYMBOLS[@]}"; do
  if ! grep -qE "\b${sym}[[:space:]]*\(" "${HEADER}"; then
    echo "ERROR: Missing C-ABI declaration '${sym}' in ${HEADER}" >&2
    exit 1
  fi
done
echo "    OK: Verified ${#REQUIRED_ABI_SYMBOLS[@]} C-ABI v1 symbols in ${HEADER}."

# Locate built rorc binary if present.
RORC_BIN=""
if [[ -x "target/debug/rorc" ]]; then
  RORC_BIN="target/debug/rorc"
elif [[ -x "target/release/rorc" ]]; then
  RORC_BIN="target/release/rorc"
fi

if [[ -n "${RORC_BIN}" ]]; then
  echo "    INFO: Using built compiler binary: ${RORC_BIN}"
else
  echo "    SKIP: No compiled rorc binary found in target/; running file & contract checks only."
fi

FAILURES=0
CHECKED=0

while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  line="${raw_line%%$'\r'}"
  if [[ -z "${line}" || "${line}" == \#* ]]; then
    continue
  fi

  ror_path="$(printf '%s' "${line%%|*}" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"
  contract="$(printf '%s' "${line#*|}" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"
  CHECKED=$((CHECKED + 1))

  if [[ ! -f "${ror_path}" ]]; then
    echo "    FAIL: Missing file ${ror_path} (contract: ${contract})" >&2
    FAILURES=$((FAILURES + 1))
    continue
  fi

  if [[ ! -s "${ror_path}" ]]; then
    echo "    FAIL: Empty (0-byte) file ${ror_path} (contract: ${contract})" >&2
    FAILURES=$((FAILURES + 1))
    continue
  fi

  if [[ -n "${RORC_BIN}" ]]; then
    "${RORC_BIN}" check "${ror_path}"
    echo "    OK: ${ror_path} passed rorc check (${contract})."
  else
    bytes="$(wc -c < "${ror_path}" | tr -d ' ')"
    echo "    OK: ${ror_path} present (${bytes} bytes, contract: ${contract})."
  fi
done < "${MATRIX}"

if [[ "${FAILURES}" -gt 0 ]]; then
  echo "ERROR: E2E smoke verification failed (${FAILURES}/${CHECKED} entries invalid)." >&2
  exit 1
fi

echo "==> Rorn E2E smoke verification passed (${CHECKED} entries checked)."
