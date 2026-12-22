#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

BASELINE_FILE="tests/compat/abi_baseline_v1.txt"
HEADER_FILE="bridge/c_abi/rorn_abi.h"
GA_MANIFEST="release/ga/ga_manifest.json"

echo "==> Checking Rorn 1.0.x LTS backward compatibility"

for required in "${BASELINE_FILE}" "${HEADER_FILE}" "${GA_MANIFEST}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [lts]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

checked=0
missing=0
while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  symbol="$(printf '%s' "${raw_line}" | sed 's/#.*$//' | xargs)"
  if [[ -z "${symbol}" ]]; then
    continue
  fi
  checked=$((checked + 1))
  if ! grep -Fq "${symbol}" "${HEADER_FILE}"; then
    echo "ERROR [lts]: Missing frozen ABI symbol/constant '${symbol}' in ${HEADER_FILE}" >&2
    missing=$((missing + 1))
  fi
done < "${BASELINE_FILE}"

if [[ "${checked}" -eq 0 ]]; then
  echo "ERROR [lts]: Baseline file ${BASELINE_FILE} contained no symbols to verify." >&2
  exit 1
fi
if [[ "${missing}" -ne 0 ]]; then
  echo "ERROR [lts]: ${missing} frozen ABI symbol(s)/constant(s) missing from ${HEADER_FILE}." >&2
  exit 1
fi
echo "    OK [lts]: All ${checked} frozen C-ABI symbols/constants present in ${HEADER_FILE}."

if command -v python3 >/dev/null 2>&1; then
  python3 - "${GA_MANIFEST}" <<'PY'
import json, sys
path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    data = json.load(fh)
if data.get("version") != "1.0.0":
    raise SystemExit(f"ERROR [lts]: Expected ga_manifest version '1.0.0', got {data.get('version')!r}")
if data.get("abi_version") != 1:
    raise SystemExit(f"ERROR [lts]: Expected ga_manifest abi_version 1, got {data.get('abi_version')!r}")
if data.get("ir_version") != 1:
    raise SystemExit(f"ERROR [lts]: Expected ga_manifest ir_version 1, got {data.get('ir_version')!r}")
print("    OK [lts]: release/ga/ga_manifest.json intact (version=1.0.0, abi=1, ir=1).")
PY
elif command -v node >/dev/null 2>&1; then
  node -e "const fs=require('fs');const d=JSON.parse(fs.readFileSync('${GA_MANIFEST}','utf8'));if(d.version!=='1.0.0'||d.abi_version!==1||d.ir_version!==1)process.exit(1);"
  echo "    OK [lts]: release/ga/ga_manifest.json intact (node)."
else
  echo "    SKIP [lts]: No python3/node found to parse ${GA_MANIFEST}."
fi

LEFTOVER_CI="$(find .github/workflows -maxdepth 1 \( -name 'phase*.yml' -o -name 'phase*.yaml' \) 2>/dev/null || true)"
if [[ -n "${LEFTOVER_CI}" ]]; then
  echo "ERROR [lts]: Legacy per-phase workflow files remain:" >&2
  echo "${LEFTOVER_CI}" >&2
  exit 1
fi
echo "    OK [lts]: Single consolidated CI workflow (.github/workflows/rorn-ci.yml)."

LEFTOVER_SCRIPTS="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${LEFTOVER_SCRIPTS}" ]]; then
  echo "ERROR [lts]: Legacy per-phase build scripts remain (keep only scripts/build_phase.sh):" >&2
  echo "${LEFTOVER_SCRIPTS}" >&2
  exit 1
fi
echo "    OK [lts]: Single consolidated phase build runner (scripts/build_phase.sh)."

echo "==> Rorn 1.0.x LTS compatibility guard passed."
