#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

DRY_RUN=0
if [[ "${1:-}" == "--dry-run" ]]; then
  DRY_RUN=1
elif [[ $# -gt 0 ]]; then
  echo "Usage: ./tooling/diag/collect_offline_diag.sh [--dry-run]" >&2
  exit 1
fi

SPEC_FILE="tooling/diag/bundle_spec.json"
ABI_HEADER="bridge/c_abi/rorn_abi.h"
OUT_FILE="dist/diag_summary.txt"

if [[ ! -s "${SPEC_FILE}" ]]; then
  echo "ERROR [diag]: Missing or empty ${SPEC_FILE}" >&2
  exit 1
fi

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${SPEC_FILE}" >/dev/null
elif command -v node >/dev/null 2>&1; then
  node -e "const fs = require('fs'); JSON.parse(fs.readFileSync('${SPEC_FILE}', 'utf8'));"
fi

REQUIRED_ARTIFACTS=(
  "release/ga/ga_manifest.json"
  "tests/compat/abi_baseline_v1.txt"
  "release/matrix/targets_matrix.json"
  "bridge/c_abi/rorn_abi.h"
)

for art in "${REQUIRED_ARTIFACTS[@]}"; do
  if [[ ! -s "${art}" ]]; then
    echo "ERROR [diag]: Missing or empty required artifact: ${art}" >&2
    exit 1
  fi
done

build_summary() {
  echo "Rorn Offline Diagnostic Summary"
  echo "telemetry_allowed=false"
  echo "network_calls=0"
  echo "env_reads=0"
  echo ""
  echo "[included_artifacts]"
  for art in "${REQUIRED_ARTIFACTS[@]}"; do
    local bytes
    bytes="$(wc -c < "${art}" | tr -d ' ')"
    echo "  ${art}: ${bytes} bytes"
  done
  echo ""
  echo "[abi_header_snapshot]"
  local abi_ver
  abi_ver="$(grep -E '^#define[[:space:]]+RORN_ABI_VERSION' "${ABI_HEADER}" || echo 'unknown')"
  echo "  ${abi_ver}"
  echo ""
  echo "[ror_source_sizes]"
  for ror_file in examples/*.ror stdlib/*.ror selfhost/*.ror; do
    if [[ -f "${ror_file}" ]]; then
      local rbytes
      rbytes="$(wc -c < "${ror_file}" | tr -d ' ')"
      echo "  ${ror_file}: ${rbytes} bytes"
    fi
  done
  echo ""
  echo "[rir_artifact_sizes]"
  local found_rir=0
  if [[ -d "target" ]]; then
    while IFS= read -r rir_file; do
      found_rir=1
      local ir_bytes
      ir_bytes="$(wc -c < "${rir_file}" | tr -d ' ')"
      echo "  ${rir_file}: ${ir_bytes} bytes"
    done < <(find target -maxdepth 3 -name '*.rir' | sort)
  fi
  if [[ "${found_rir}" -eq 0 ]]; then
    echo "  (no built .rir files present under target/)"
  fi
}

if [[ "${DRY_RUN}" -eq 1 ]]; then
  build_summary
else
  mkdir -p dist
  build_summary > "${OUT_FILE}"
  echo "OK [diag]: Wrote offline summary to ${OUT_FILE} (no network, no PII, no .env reads)."
fi
