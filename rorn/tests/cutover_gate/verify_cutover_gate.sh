#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

FILES=(
  "release/v1_0/cutover_manifest.json"
  "release/v1_0/v1_0_signoff.md"
  "bridge/include/rorn_abi.h"
  "interop/wasm/rorn_contract.wit"
  "bridge/ffi_rs/Cargo.toml"
  "tests/rir_decoder_rs/Cargo.toml"
  "tests/shard_engine_rs/Cargo.toml"
)

echo "==> Running Rorn Phase 28 Final Offline Production Cutover Gate"

for required in "${FILES[@]}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [cutover_gate]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool release/v1_0/cutover_manifest.json >/dev/null
  python3 - "${ROOT_DIR}" <<'PY'
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
manifest = json.loads(
    (root / "release/v1_0/cutover_manifest.json").read_text(encoding="utf-8")
)

assert manifest.get("version") == "1.0.0", "cutover version must be 1.0.0"
assert manifest.get("phases_covered") == "0-28", "cutover phases must be 0-28"
assert manifest.get("offline_only") is True, "cutover must be offline-only"

expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
assert manifest.get("android_abis") == expected_abis, "all 4 Android ABIs are required"

expected_crates = [
    "bridge/ffi_rs/Cargo.toml",
    "tests/rir_decoder_rs/Cargo.toml",
    "tests/shard_engine_rs/Cargo.toml",
]
assert manifest.get("rust_crates") == expected_crates, "all 3 Rust cutover crates are required"

print("    OK [cutover_gate]: v1.0 manifest, offline lock, Android ABIs, and Rust crates agree.")
PY
else
  echo "    WARN [cutover_gate]: python3 unavailable; skipped JSON syntax and cutover assertions."
fi

if command -v cargo >/dev/null 2>&1; then
  manifests=(
    "bridge/ffi_rs/Cargo.toml"
    "tests/rir_decoder_rs/Cargo.toml"
    "tests/shard_engine_rs/Cargo.toml"
  )
  for manifest in "${manifests[@]}"; do
    echo "    INFO [cutover_gate]: cargo check --offline ${manifest}"
    if cargo check --offline --manifest-path "${ROOT_DIR}/${manifest}"; then
      echo "    OK [cutover_gate]: ${manifest} passed cargo check --offline."
    else
      echo "ERROR [cutover_gate]: ${manifest} failed cargo check --offline." >&2
      exit 1
    fi
  done
else
  echo "    SKIP [cutover_gate]: cargo unavailable; offline Rust checks cannot execute on this host."
fi

if [[ -x "${ROOT_DIR}/target/debug/rorc" ]]; then
  RORC="${ROOT_DIR}/target/debug/rorc"
elif [[ -x "${ROOT_DIR}/target/release/rorc" ]]; then
  RORC="${ROOT_DIR}/target/release/rorc"
else
  RORC=""
fi

if [[ -n "${RORC}" ]]; then
  TMP_DIR="$(mktemp -d "${ROOT_DIR}/.cutover_rir.XXXXXX")"
  trap 'if [[ -n "${TMP_DIR:-}" && -d "${TMP_DIR}" ]]; then rm -rf -- "${TMP_DIR}"; fi' EXIT
  for source in examples/hello.ror examples/tiny_growable_ai.ror selfhost/stage1_check.ror; do
    if [[ -f "${source}" ]]; then
      name="$(basename "${source}" .ror)"
      "${RORC}" build "${source}" -o "${TMP_DIR}/${name}.one.rir"
      "${RORC}" build "${source}" -o "${TMP_DIR}/${name}.two.rir"
      cmp -s "${TMP_DIR}/${name}.one.rir" "${TMP_DIR}/${name}.two.rir"
      magic="$(dd if="${TMP_DIR}/${name}.one.rir" bs=4 count=1 2>/dev/null)"
      [[ "${magic}" == "RORI" ]] || {
        echo "ERROR [cutover_gate]: ${source} did not produce RORI magic" >&2
        exit 1
      }
      echo "    OK [cutover_gate]: ${source} compiled twice to identical RORI bytecode."
    fi
  done
else
  echo "    SKIP [cutover_gate]: rorc binary unavailable; live .ror to .rir execution is deferred."
fi

for gate in \
  "tests/rir_roundtrip/verify_rir_roundtrip.sh" \
  "tests/vm_smoke/verify_shard_and_vm.sh" \
  "tests/abi_parity/verify_abi_parity.sh" \
  "tests/release_bench/verify_release_bench.sh"; do
  if [[ ! -s "${gate}" ]]; then
    echo "ERROR [cutover_gate]: Missing cutover prerequisite: ${gate}" >&2
    exit 1
  fi
done

for token in "28" "--all"; do
  if ! grep -nF -- "${token}" "${ROOT_DIR}/scripts/build_phase.sh" >/dev/null 2>&1; then
    echo "ERROR [cutover_gate]: scripts/build_phase.sh does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${ROOT_DIR}/.github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    echo "ERROR [cutover_gate]: rorn-ci.yml does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [cutover_gate]: consolidated build and CI references include Phase 28."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [cutover_gate]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [cutover_gate]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [cutover_gate]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [cutover_gate]: zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn v1.0.0 Phase 28 production cutover gate passed."
