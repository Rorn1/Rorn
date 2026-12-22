#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Verifying Rorn Phase 8 (Native Kernels, Multi-ABI Matrix & Unified CI) structure"
REQUIRED_FILES=(
  ".github/workflows/rorn-ci.yml"
  "ai/kernels_native/README.md"
  "ai/kernels_native/simd_plan.md"
  "ai/kernels_native/verify_kernels.sh"
  "release/matrix/targets_matrix.json"
  "release/RELEASE_CHECKLIST.md"
  "README.md"
  "scripts/build_phase8.sh"
)

for file in "${REQUIRED_FILES[@]}"; do
  if [[ ! -s "${file}" ]]; then
    echo "ERROR: Missing or empty required file: ${file}" >&2
    exit 1
  fi
done
echo "    OK: All ${#REQUIRED_FILES[@]} required Phase 8 files present."

bash -n ai/kernels_native/verify_kernels.sh
bash -n scripts/build_phase8.sh
echo "    OK: Phase 8 shell scripts passed syntax validation."

echo "==> Confirming consolidated CI (no leftover phase*.yml workflows)"
LEFTOVER="$(find .github/workflows -maxdepth 1 -name 'phase*.yml' -o -name 'phase*.yaml' 2>/dev/null || true)"
if [[ -n "${LEFTOVER}" ]]; then
  echo "ERROR: Legacy per-phase workflow files remain; remove them in favor of .github/workflows/rorn-ci.yml:" >&2
  echo "${LEFTOVER}" >&2
  exit 1
fi
echo "    OK: Single consolidated workflow .github/workflows/rorn-ci.yml active."

echo "==> Validating release/matrix/targets_matrix.json"
if command -v python3 >/dev/null 2>&1; then
  python3 - <<'PY'
import json
data = json.load(open("release/matrix/targets_matrix.json", encoding="utf-8"))
targets = data.get("targets", [])
abis = {t.get("abi") for t in targets if t.get("platform") == "android"}
required_abis = {"arm64-v8a", "armeabi-v7a", "x86", "x86_64"}
missing = required_abis - abis
assert not missing, f"Missing Android ABIs in targets_matrix.json: {sorted(missing)}"
platforms = {t.get("platform") for t in targets}
for p in ("android", "desktop", "web"):
    assert p in platforms, f"Missing platform '{p}' in targets_matrix.json"
print(f"    OK: targets_matrix.json valid ({len(targets)} targets; all 4 Android ABIs, desktop, web).")
PY
elif command -v node >/dev/null 2>&1; then
  node -e "const d = JSON.parse(require('fs').readFileSync('release/matrix/targets_matrix.json','utf8')); const abis = new Set(d.targets.filter(t=>t.platform==='android').map(t=>t.abi)); for (const a of ['arm64-v8a','armeabi-v7a','x86','x86_64']) { if (!abis.has(a)) process.exit(1); } console.log('    OK: targets_matrix.json valid (node).');"
elif command -v jq >/dev/null 2>&1; then
  jq empty release/matrix/targets_matrix.json
  echo "    OK: targets_matrix.json valid (jq)."
else
  echo "    SKIP: No offline JSON validator found (python3/node/jq)."
fi

echo "==> Running ai/kernels_native/verify_kernels.sh"
bash ai/kernels_native/verify_kernels.sh

echo "==> Rorn Phase 8 verification completed."
