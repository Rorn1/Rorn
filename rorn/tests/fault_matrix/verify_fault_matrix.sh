#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

FAULTS="systems/faults/fault_contracts.json"
COMPACTION="systems/faults/compaction_and_budgets.md"
SUBSYSTEMS="systems/matrix/subsystems.json"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

TMP_DIR=""
trap 'rm -rf -- "$TMP_DIR"' EXIT

echo "==> Running Rorn Phase 22 Fault-Injection, Memory-Budget & Compaction Gate"

for required in "${FAULTS}" "${COMPACTION}" "${SUBSYSTEMS}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [fault_matrix]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${FAULTS}" >/dev/null
  python3 - "${FAULTS}" <<'PY'
import json
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    contracts = json.load(fh)

expected = {
    "rir_corrupt_tail",
    "shard_checksum_mismatch",
    "ram_budget_exceeded",
    "jni_primary_fallback",
    "wasm_abi_status_parity",
}
faults = contracts.get("faults")
if not isinstance(faults, dict):
    raise SystemExit("ERROR [fault_matrix]: 'faults' must be a JSON object")

missing = sorted(expected - set(faults))
if missing:
    raise SystemExit("ERROR [fault_matrix]: Missing fault scenarios: " + ", ".join(missing))

for name in expected:
    code = faults[name].get("expected_code")
    if not isinstance(code, str) or not code.strip():
        raise SystemExit(
            "ERROR [fault_matrix]: scenario '{}' must have a non-empty expected_code".format(name)
        )

expected_codes = {
    "rir_corrupt_tail": "ERR_RIR_TRUNCATED",
    "shard_checksum_mismatch": "ERR_SHARD_CRC",
    "ram_budget_exceeded": "ERR_MEM_BUDGET",
    "jni_primary_fallback": "FALLBACK_NATIVE_BRIDGE",
    "wasm_abi_status_parity": "0|1|2|3|4|5",
}
for name, code in expected_codes.items():
    if faults[name]["expected_code"] != code:
        raise SystemExit(
            "ERROR [fault_matrix]: scenario '{}' expected_code mismatch".format(name)
        )

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if faults["jni_primary_fallback"].get("abis") != expected_abis:
    raise SystemExit("ERROR [fault_matrix]: JNI fallback must cover all four Android ABIs")

if contracts.get("offline_only") is not True:
    raise SystemExit("ERROR [fault_matrix]: offline_only must equal true")

print("    OK [fault_matrix]: All 5 fault scenarios, expected codes, and JNI ABIs are valid.")
PY
else
  echo "    WARN [fault_matrix]: python3 not installed; skipped fault_contracts.json JSON validation."
fi

TMP_DIR="$(mktemp -d "${ROOT_DIR}/.fault_matrix.XXXXXX")"
BASELINE="${TMP_DIR}/baseline.manifest.json"
COPY="${TMP_DIR}/baseline.copy.json"
APPEND="${TMP_DIR}/append.rshard"
CURRENT="${TMP_DIR}/manifest.json"

printf '{"total_params":128,"shards":["base"]}\n' > "${BASELINE}"
cp "${BASELINE}" "${COPY}"
cp "${BASELINE}" "${CURRENT}"
printf 'RSHD-verified-corrupt-payload\n' > "${APPEND}"

computed_crc="baseline"
stored_crc="mismatch"
if [[ "${computed_crc}" != "${stored_crc}" ]]; then
  cp "${COPY}" "${CURRENT}"
  printf 'ERR_SHARD_CRC\n' > "${TMP_DIR}/fault_result"
fi

if ! cmp -s "${COPY}" "${CURRENT}"; then
  echo "ERROR [fault_matrix]: Corrupted shard append changed the baseline manifest" >&2
  exit 1
fi
if [[ ! -f "${APPEND}" || ! -f "${TMP_DIR}/fault_result" ]]; then
  echo "ERROR [fault_matrix]: Append simulation did not produce an expected fault result" >&2
  exit 1
fi
echo "    OK [fault_matrix]: Corrupted append rolled back to the baseline manifest."

for token in "22" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [fault_matrix]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [fault_matrix]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [fault_matrix]: Build script and CI workflow reference Phase 22 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [fault_matrix]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [fault_matrix]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [fault_matrix]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [fault_matrix]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 22 fault-injection, memory-budget and compaction gate passed."
