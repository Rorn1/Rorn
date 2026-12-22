#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

SUBSYSTEMS="systems/matrix/subsystems.json"
INVARIANTS="systems/matrix/cross_system_invariants.md"
ABI_SYMBOLS="tests/systems_gate/abi_symbols.txt"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

echo "==> Running Rorn Phase 21 Multi-System Offline Architecture Gate"

for required in "${SUBSYSTEMS}" "${INVARIANTS}" "${ABI_SYMBOLS}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [systems_gate]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${SUBSYSTEMS}" >/dev/null
  python3 - "${SUBSYSTEMS}" <<'PY'
import json
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    catalog = json.load(fh)

expected = {
    "compiler_ir",
    "shard_engine",
    "c_abi_bridge",
    "android_jni_multi_abi",
    "wasm_wit_runtime",
    "python_js_swift_bindings",
    "bench_telemetry_local",
}
subsystems = catalog.get("subsystems")
if not isinstance(subsystems, dict):
    raise SystemExit("ERROR [systems_gate]: 'subsystems' must be a JSON object")

missing = sorted(expected - set(subsystems))
extra = sorted(set(subsystems) - expected)
if missing:
    raise SystemExit("ERROR [systems_gate]: Missing subsystems: " + ", ".join(missing))
if extra:
    raise SystemExit("ERROR [systems_gate]: Unexpected subsystems: " + ", ".join(extra))

if catalog.get("offline_only") is not True:
    raise SystemExit("ERROR [systems_gate]: top-level offline_only must equal true")

for name in expected:
    if subsystems[name].get("offline_only") is not True:
        raise SystemExit(
            "ERROR [systems_gate]: subsystem '{}' offline_only must equal true".format(name)
        )

android = subsystems["android_jni_multi_abi"]
expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if android.get("abis") != expected_abis:
    raise SystemExit(
        "ERROR [systems_gate]: Android ABIs must exactly match "
        + ", ".join(expected_abis)
    )

print("    OK [systems_gate]: All 7 subsystems are offline-only and Android ABIs match.")
PY
else
  echo "    WARN [systems_gate]: python3 not installed; skipped subsystems.json JSON validation."
fi

header_found=0
while IFS= read -r -d '' header; do
  header_found=1
  while IFS= read -r symbol || [[ -n "${symbol}" ]]; do
    symbol="${symbol%$'\r'}"
    [[ -z "${symbol}" ]] && continue
    if grep -q -- "${symbol}" "${header}"; then
      echo "    OK [systems_gate]: Found ABI marker '${symbol}' in ${header}"
    else
      echo "    WARN [systems_gate]: ABI marker '${symbol}' is not yet present in ${header}"
    fi
  done < "${ABI_SYMBOLS}"
done < <(find . -type f -name 'rorn_abi.h' -print0)

if [[ "${header_found}" -eq 0 ]]; then
  echo "    WARN [systems_gate]: No rorn_abi.h found under rorn/; ABI marker scan skipped."
fi

for token in "21" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [systems_gate]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [systems_gate]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [systems_gate]: Build script and CI workflow reference Phase 21 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [systems_gate]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [systems_gate]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [systems_gate]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [systems_gate]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 21 multi-system offline architecture gate passed."
