#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Verifying Rorn v1.0.0 GA artifacts"

REQUIRED_FILES=(
  "registry_local/README.md"
  "registry_local/index.json"
  "release/ga/NOTES.md"
  "release/ga/ga_manifest.json"
  "release/ga/verify_ga.sh"
  "docs/ARCHITECTURE.md"
  "docs/QUICKSTART.md"
  "release/rc1/SECURITY_AUDIT.md"
  "release/rc1/rc1_manifest.json"
  ".github/workflows/rorn-ci.yml"
  "scripts/build_phase.sh"
)

for file in "${REQUIRED_FILES[@]}"; do
  if [[ ! -s "${file}" ]]; then
    echo "ERROR [ga]: Missing or empty required file: ${file}" >&2
    exit 1
  fi
done
echo "    OK [ga]: All ${#REQUIRED_FILES[@]} required GA files present and non-empty."

validate_json_file() {
  local path="$1"
  if command -v python3 >/dev/null 2>&1; then
    python3 -m json.tool "${path}" >/dev/null
    echo "    OK [ga]: ${path} is valid JSON (python3)."
  elif command -v node >/dev/null 2>&1; then
    node -e "const fs = require('fs'); JSON.parse(fs.readFileSync('${path}', 'utf8'));"
    echo "    OK [ga]: ${path} is valid JSON (node)."
  elif command -v jq >/dev/null 2>&1; then
    jq empty "${path}"
    echo "    OK [ga]: ${path} is valid JSON (jq)."
  else
    echo "    SKIP [ga]: No offline JSON validator found (python3/node/jq) for ${path}."
  fi
}

validate_json_file "registry_local/index.json"
validate_json_file "release/ga/ga_manifest.json"

LEFTOVER_CI="$(find .github/workflows -maxdepth 1 \( -name 'phase*.yml' -o -name 'phase*.yaml' \) 2>/dev/null || true)"
if [[ -n "${LEFTOVER_CI}" ]]; then
  echo "ERROR [ga]: Legacy per-phase workflow files remain:" >&2
  echo "${LEFTOVER_CI}" >&2
  exit 1
fi
echo "    OK [ga]: Single consolidated CI workflow (.github/workflows/rorn-ci.yml)."

LEFTOVER_SCRIPTS="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${LEFTOVER_SCRIPTS}" ]]; then
  echo "ERROR [ga]: Legacy per-phase build scripts remain (keep only scripts/build_phase.sh):" >&2
  echo "${LEFTOVER_SCRIPTS}" >&2
  exit 1
fi
echo "    OK [ga]: Single consolidated phase build runner (scripts/build_phase.sh)."

echo "==> Rorn v1.0.0 GA verification passed."
