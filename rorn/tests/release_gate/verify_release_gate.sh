#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

MANIFEST="release/handoff/handoff_manifest.json"
SIGNOFF="release/handoff/offline_signoff.md"
CHECKLIST="release/RELEASE_CHECKLIST.md"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

echo "==> Running Rorn Phase 20 Final Offline Release & Handoff Gate"

for required in "${SIGNOFF}" "${MANIFEST}" "${CHECKLIST}" "${BUILD_SCRIPT}" "${CI_WORKFLOW}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [release_gate]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${MANIFEST}" >/dev/null
  python3 - "${MANIFEST}" <<'PY'
import json
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    manifest = json.load(fh)

required = (
    "schema_version",
    "language",
    "extension",
    "ir_extension",
    "shard_extension",
    "phases_covered",
    "ci_workflow",
    "build_script",
    "android_abis",
    "offline_only",
)
missing = [key for key in required if key not in manifest]
if missing:
    raise SystemExit("ERROR [release_gate]: Missing manifest keys: " + ", ".join(missing))

if manifest["offline_only"] is not True:
    raise SystemExit("ERROR [release_gate]: offline_only must equal true")

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if manifest["android_abis"] != expected_abis:
    raise SystemExit(
        "ERROR [release_gate]: android_abis must exactly match "
        + ", ".join(expected_abis)
    )

expected_phases = list(range(21))
if manifest["phases_covered"] != expected_phases:
    raise SystemExit("ERROR [release_gate]: phases_covered must contain 0 through 20")

if manifest["ci_workflow"] != ".github/workflows/rorn-ci.yml":
    raise SystemExit("ERROR [release_gate]: ci_workflow is not consolidated")
if manifest["build_script"] != "scripts/build_phase.sh":
    raise SystemExit("ERROR [release_gate]: build_script is not consolidated")

print("    OK [release_gate]: handoff manifest fields, phases, ABIs, and offline_only are valid.")
PY
else
  echo "    WARN [release_gate]: python3 not installed; skipped handoff_manifest.json JSON validation."
fi

for token in "20" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [release_gate]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [release_gate]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [release_gate]: Unified build script and CI workflow reference Phase 20 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [release_gate]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [release_gate]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [release_gate]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [release_gate]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 20 final offline release and handoff gate passed."
