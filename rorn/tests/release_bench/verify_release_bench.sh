#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

FILES=(
  "bench/suite/budget_targets.json"
  "release/v1_rc/rc_manifest.json"
  "bridge/ffi_rs/Cargo.toml"
  "tests/rir_decoder_rs/Cargo.toml"
  "tests/shard_engine_rs/Cargo.toml"
)

echo "==> Running Rorn Phase 27 Offline Benchmarks & Release-RC Gate"

for required in "${FILES[@]}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [release_bench]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool bench/suite/budget_targets.json >/dev/null
  python3 -m json.tool release/v1_rc/rc_manifest.json >/dev/null

  python3 - "${ROOT_DIR}" <<'PY'
import sys
from pathlib import Path
import json

root = Path(sys.argv[1])
targets = json.loads((root / "bench/suite/budget_targets.json").read_text(encoding="utf-8"))
manifest = json.loads((root / "release/v1_rc/rc_manifest.json").read_text(encoding="utf-8"))

if targets.get("offline_only") is not True:
    raise SystemExit("ERROR [release_bench]: budget_targets.offline_only must be true")
if manifest.get("offline_only") is not True:
    raise SystemExit("ERROR [release_bench]: rc_manifest.offline_only must be true")
if manifest.get("phases_covered") != "0-27":
    raise SystemExit("ERROR [release_bench]: rc_manifest.phases_covered must be 0-27")
if targets.get("ram_reduction_factor_min", 0) < 10:
    raise SystemExit("ERROR [release_bench]: ram_reduction_factor_min must be >= 10")
expected_abis = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64"]
if targets.get("android_abis") != expected_abis:
    raise SystemExit("ERROR [release_bench]: all 4 Android ABIs are required")
if targets.get("required_rir_magic") != "RORI":
    raise SystemExit("ERROR [release_bench]: required RIR magic must be RORI")
if targets.get("required_shard_magic") != "RSHD":
    raise SystemExit("ERROR [release_bench]: required shard magic must be RSHD")

print("    OK [release_bench]: JSON contracts, offline flags, 0-27 phase coverage, and 4-ABI targets agree.")
PY
else
  echo "    WARN [release_bench]: python3 unavailable; skipped JSON syntax and contract validation."
fi

ROR_COUNT=0
ROR_BYTES=0
while IFS= read -r -d '' source; do
  ROR_COUNT=$((ROR_COUNT + 1))
  size="$(wc -c < "${source}")"
  ROR_BYTES=$((ROR_BYTES + size))
  printf '    INFO [release_bench]: source %s = %s bytes\n' "${source#"${ROOT_DIR}/"}" "${size}"
done < <(
  for directory in examples selfhost; do
    if [[ -d "${directory}" ]]; then
      find "${directory}" -type f -name '*.ror' -print0
    fi
  done
)

if [[ "${ROR_COUNT}" -eq 0 ]]; then
  echo "    INFO [release_bench]: no existing examples/*.ror or selfhost/*.ror inputs found; source-size reporting is cleanly skipped."
else
  echo "    OK [release_bench]: measured ${ROR_COUNT} Rorn source file(s), ${ROR_BYTES} bytes total."
fi

echo "    INFO [release_bench]: Rust crate bridge/ffi_rs (offline FFI bridge)"
echo "    INFO [release_bench]: Rust crate tests/rir_decoder_rs (std-only RORI decoder)"
echo "    INFO [release_bench]: Rust crate tests/shard_engine_rs (std-only RSHD/VM engine)"

for token in "27" "--all"; do
  if ! grep -nF -- "${token}" "${ROOT_DIR}/scripts/build_phase.sh" >/dev/null 2>&1; then
    echo "ERROR [release_bench]: scripts/build_phase.sh does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${ROOT_DIR}/.github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    echo "ERROR [release_bench]: rorn-ci.yml does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [release_bench]: build script and CI workflow reference Phase 27 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [release_bench]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [release_bench]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [release_bench]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [release_bench]: Zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 27 offline benchmark and release-RC gate passed."
