#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY="release/v1_0_3/budget_policy.md"
TARGETS="bench/suite/budget_targets.json"
BUILDER="scripts/build_phase.sh"
CI=".github/workflows/rorn-ci.yml"

for required in "${POLICY}" "${TARGETS}" "${BUILDER}" "${CI}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [budget_selfhost]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

echo '==> Running Rorn Phase 31 .ror Byte-Budget & Self-Host Gate'

ROR_COUNT=0
while IFS= read -r -d '' source; do
  ROR_COUNT=$((ROR_COUNT + 1))
  size="$(wc -c < "${source}")"
  relative="${source#"${ROOT_DIR}/"}"
  printf '    BUDGET [budget_selfhost]: %s = %s bytes\n' "${relative}" "${size}"
  if (( size > 5120)); then
    echo "    WARN [budget_selfhost]: ${relative} exceeds the 5120-byte baseline."
  elif (( size <= 2048)); then
    echo "    OK [budget_selfhost]: ${relative} meets the 1-2 KB compact target."
  fi
done < <(
  for directory in examples selfhost; do
    if [[ -d "${directory}" ]]; then
      find "${directory}" -type f -name '*.ror' -print0
    fi
  done
)

if [[ "${ROR_COUNT}" -eq 0 ]]; then
  echo "    INFO [budget_selfhost]: no examples/ or selfhost/ .ror fixtures found; size audit is cleanly skipped."
else
  echo "    OK [budget_selfhost]: measured ${ROR_COUNT} .ror fixture(s)."
fi

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${TARGETS}" >/dev/null
  python3 - "${ROOT_DIR}" <<'PY'
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
targets = json.loads(
    (root / "bench/suite/budget_targets.json").read_text(encoding="utf-8")
)

assert targets["source_target_kb_max"] <= 2.0, \
    "source_target_kb_max must be <= 2.0 KB"
assert targets["baseline_source_kb"] >= 5.0, \
    "baseline_source_kb must be >= 5.0 KB"

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
assert targets["android_abis"] == expected_abis, \
    "all 4 Android ABIs are required"

print("    OK [budget_selfhost]: compact target, 5 KB baseline, and 4-ABI budget contract agree.")
PY
else
  echo "    WARN [budget_selfhost]: python3 unavailable; skipped JSON and 4-ABI budget assertions."
fi

for token in "31" "--all"; do
  if ! grep -nF -- "${token}" "${BUILDER}" >/dev/null 2>&1; then
    echo "ERROR [budget_selfhost]: ${BUILDER} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI}" >/dev/null 2>&1; then
    echo "ERROR [budget_selfhost]: ${CI} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [budget_selfhost]: build script and CI workflow reference Phase 31 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [budget_selfhost]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [budget_selfhost]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [budget_selfhost]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [budget_selfhost]: zero stray phase workflows/build scripts and zero committed .env files."
echo '==> Rorn Phase 31 .ror byte-budget and self-host gate passed.'
