#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

FILES=(
  "release/v1_0_2/e2e_runbook.md"
  "interop/python/rorn_ctypes.py"
  "bridge/include/rorn_abi.h"
  "scripts/build_phase.sh"
  ".github/workflows/rorn-ci.yml"
)

echo "==> Running Rorn Phase 30 End-to-End Offline Execution Gate"

for required in "${FILES[@]}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [e2e_offline]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 "$ROOT_DIR/interop/python/rorn_ctypes.py" --self-test
else
  echo "    WARN [e2e_offline]: python3 unavailable; skipped ctypes constant smoke."
fi

MANIFESTS=(
  "bridge/ffi_rs/Cargo.toml"
  "tests/rir_decoder_rs/Cargo.toml"
  "tests/shard_engine_rs/Cargo.toml"
)

for manifest in "${MANIFESTS[@]}"; do
  if [[ ! -f "${manifest}" ]]; then
    echo "ERROR [e2e_offline]: Missing Cargo manifest: ${manifest}" >&2
    exit 1
  fi
done

OFFLINE_CARGO_ENABLED=0
if [[ "${RORN_RUN_CARGO_OFFLINE:-0}" == "1" ]]; then
  OFFLINE_CARGO_ENABLED=1
elif [[ -f "${ROOT_DIR}/.cargo/config.toml" ]] && grep -qi 'vendor' "${ROOT_DIR}/.cargo/config.toml"; then
  OFFLINE_CARGO_ENABLED=1
fi

if command -v cargo >/dev/null 2>&1 && [[ "${OFFLINE_CARGO_ENABLED}" -eq 1 ]]; then
  for manifest in "${MANIFESTS[@]}"; do
    echo "    INFO [e2e_offline]: cargo test --offline --manifest-path ${manifest}"
    if cargo test --offline --manifest-path "${ROOT_DIR}/${manifest}"; then
      echo "    OK [e2e_offline]: ${manifest} passed cargo test --offline."
    else
      echo "ERROR [e2e_offline]: ${manifest} failed cargo test --offline." >&2
      exit 1
    fi
  done
elif command -v cargo >/dev/null 2>&1; then
  echo "    SKIP [e2e_offline]: cargo present but offline execution is not enabled; set RORN_RUN_CARGO_OFFLINE=1 or provide a vendor-backed .cargo/config.toml."
else
  echo "    SKIP [e2e_offline]: cargo unavailable; offline Rust test execution is not possible on this host."
fi

ROR_COUNT=0
while IFS= read -r -d '' source; do
  ROR_COUNT=$((ROR_COUNT + 1))
  size="$(wc -c < "${source}")"
  printf '    SAMPLE [e2e_offline]: %s = %s bytes\n' "${source#"${ROOT_DIR}/"}" "${size}"
done < <(
  for directory in examples selfhost; do
    if [[ -d "${directory}" ]]; then
      find "${directory}" -type f -name '*.ror' -print0
    fi
  done
)
if [[ "${ROR_COUNT}" -eq 0 ]]; then
  echo "    INFO [e2e_offline]: no .ror samples found; sample-size check is cleanly skipped."
fi

if [[ -f "release/v1_0_1/lock_targets.txt" ]]; then
  echo "    OK [e2e_offline]: Phase 29 artifact lock targets are present."
else
  echo "    WARN [e2e_offline]: Phase 29 artifact lock targets not found; artifact-lock verification is deferred."
fi

for token in "30" "--all"; do
  if ! grep -nF -- "${token}" "${ROOT_DIR}/scripts/build_phase.sh" >/dev/null 2>&1; then
    echo "ERROR [e2e_offline]: scripts/build_phase.sh does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${ROOT_DIR}/.github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    echo "ERROR [e2e_offline]: rorn-ci.yml does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [e2e_offline]: build script and CI workflow reference Phase 30 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [e2e_offline]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [e2e_offline]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [e2e_offline]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [e2e_offline]: zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 30 end-to-end offline execution gate passed."
