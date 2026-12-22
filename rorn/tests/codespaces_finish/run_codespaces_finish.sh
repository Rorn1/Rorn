#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

PASS_COUNT=0
SKIP_COUNT=0

pass() {
  PASS_COUNT=$((PASS_COUNT + 1))
  echo "PASS [codespaces_finish]: $1"
}

skip() {
  SKIP_COUNT=$((SKIP_COUNT + 1))
  echo "SKIP [codespaces_finish]: $1"
}

fail() {
  echo "FAIL [codespaces_finish]: $1" >&2
  exit 1
}

echo "==> Running Rorn Phase 32 Codespaces Final Offline Finish"

for required in \
  "release/v1_0_4/final_finish_report.md" \
  "scripts/build_phase.sh" \
  ".github/workflows/rorn-ci.yml"; do
  if [[ ! -s "${required}" ]]; then
    fail "missing or empty required file: ${required}"
  fi
done
pass "required Phase 32 files exist"

for verifier in \
  "tests/artifact_lock/verify_artifact_lock.sh" \
  "tests/cutover_gate/verify_cutover_gate.sh" \
  "tests/e2e_offline/verify_e2e_offline.sh" \
  "tests/budget_selfhost/verify_budget_selfhost.sh" \
  "tests/rir_roundtrip/verify_rir_roundtrip.sh" \
  "tests/vm_smoke/verify_shard_and_vm.sh" \
  "tests/abi_parity/verify_abi_parity.sh"; do
  if [[ -f "${verifier}" && -x "${verifier}" ]]; then
    echo "==> Running ${verifier}"
    if bash "${verifier}"; then
      pass "${verifier}"
    else
      fail "${verifier}"
    fi
  elif [[ -f "${verifier}" ]]; then
    echo "==> Running ${verifier}"
    if bash "${verifier}"; then
      pass "${verifier}"
    else
      fail "${verifier}"
    fi
  else
    skip "${verifier} is not present"
  fi
done

if command -v python3 >/dev/null 2>&1 &&
   [[ -f "interop/python/rorn_ctypes.py" ]]; then
  if python3 "interop/python/rorn_ctypes.py" --self-test; then
    pass "Python ctypes constant smoke"
  else
    fail "Python ctypes constant smoke"
  fi
else
  skip "Python ctypes smoke unavailable"
fi

MANIFESTS=(
  "bridge/ffi_rs/Cargo.toml"
  "tests/rir_decoder_rs/Cargo.toml"
  "tests/shard_engine_rs/Cargo.toml"
)

for manifest in "${MANIFESTS[@]}"; do
  if [[ ! -f "${manifest}" ]]; then
    fail "missing Cargo manifest: ${manifest}"
  fi
done

OFFLINE_CARGO=0
if [[ "${RORN_RUN_CARGO_OFFLINE:-0}" == "1" ]]; then
  OFFLINE_CARGO=1
elif [[ -f "${ROOT_DIR}/.cargo/config.toml" ]] &&
     grep -qi 'vendor' "${ROOT_DIR}/.cargo/config.toml"; then
  OFFLINE_CARGO=1
fi

if command -v cargo >/dev/null 2>&1 && [[ "${OFFLINE_CARGO}" -eq 1 ]]; then
  for manifest in "${MANIFESTS[@]}"; do
    echo "==> cargo test --offline --manifest-path ${manifest}"
    if cargo test --offline --manifest-path "${ROOT_DIR}/${manifest}"; then
      pass "${manifest} cargo test --offline"
    else
      fail "${manifest} cargo test --offline"
    fi
  done
elif command -v cargo >/dev/null 2>&1; then
  skip "Cargo exists but offline vendor/cache execution is not enabled"
else
  skip "Cargo/rustc toolchain unavailable"
fi

for token in "32" "--all"; do
  if ! grep -nF -- "${token}" "scripts/build_phase.sh" >/dev/null 2>&1; then
    fail "scripts/build_phase.sh missing '${token}'"
  fi
  if ! grep -nF -- "${token}" ".github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    fail ".github/workflows/rorn-ci.yml missing '${token}'"
  fi
done
pass "Phase 32 and --all references are present"

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  fail "stray legacy workflow files remain:${leftover_ci//$'\n'/ }"
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  fail "stray legacy phase runner files remain:${leftover_scripts//$'\n'/ }"
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  fail "committed .env files remain:${env_files//$'\n'/ }"
fi
pass "zero stray phase workflows/build scripts and zero .env files"

echo "==> PASS=${PASS_COUNT} SKIP=${SKIP_COUNT}"
echo "PASS [codespaces_finish]: Rorn Phase 32 final offline finish gate"
