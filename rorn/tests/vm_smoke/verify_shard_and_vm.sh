#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

SHARD_MANIFEST="tests/shard_engine_rs/Cargo.toml"
SHARD_SOURCE="tests/shard_engine_rs/src/lib.rs"
RECOVERY_POLICY="ai/recovery/recovery_policy.md"
FAULT_CONTRACT="systems/faults/fault_contracts.json"
BUILD_SCRIPT="scripts/build_phase.sh"
CI_WORKFLOW=".github/workflows/rorn-ci.yml"

TMP_DIR=""
trap 'rm -rf -- "$TMP_DIR"' EXIT

echo '==> Running Rorn Phase 25 `.rshard` Engine & Offline VM Smoke Gate'

for required in "${SHARD_MANIFEST}" "${SHARD_SOURCE}" "${RECOVERY_POLICY}" "${FAULT_CONTRACT}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [vm_smoke]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v cargo >/dev/null 2>&1; then
  if cargo test --manifest-path "${SHARD_MANIFEST}" --offline; then
    echo "    OK [vm_smoke]: Rust shard engine and VM tests passed with cargo --offline."
  else
    echo "ERROR [vm_smoke]: Rust shard engine and VM cargo test failed." >&2
    exit 1
  fi
elif command -v rustc >/dev/null 2>&1; then
  TMP_DIR="$(mktemp -d)"
  rustc --edition=2021 --test "${SHARD_SOURCE}" -o "${TMP_DIR}/rorn_shard_engine_tests"
  "${TMP_DIR}/rorn_shard_engine_tests"
  echo "    OK [vm_smoke]: Rust shard engine and VM tests passed with rustc --test."
else
  echo "    SKIP [vm_smoke]: neither cargo nor rustc is available; skipped Rust shard/VM tests."
fi

for token in "25" "--all"; do
  if ! grep -nF -- "${token}" "${BUILD_SCRIPT}" >/dev/null 2>&1; then
    echo "ERROR [vm_smoke]: ${BUILD_SCRIPT} does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${CI_WORKFLOW}" >/dev/null 2>&1; then
    echo "ERROR [vm_smoke]: ${CI_WORKFLOW} does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [vm_smoke]: Build script and CI workflow reference Phase 25 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [vm_smoke]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [vm_smoke]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [vm_smoke]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [vm_smoke]: Zero stray phase workflows/build scripts and zero committed .env files."
echo '==> Rorn Phase 25 `.rshard` engine and offline VM smoke gate passed.'
