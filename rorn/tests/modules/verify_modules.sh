#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

required=(
  compiler/src/modules.rs
  compiler/src/linker_rir.rs
  registry_local/index.json
  registry_local/rorn.lock.json
  tests/modules/pass/01_mod_tree/main.ror
  tests/modules/pass/01_mod_tree/math_mod.ror
  tests/modules/pass/02_visibility/main.ror
  tests/modules/pass/02_visibility/secret_mod.ror
  tests/modules/pass/03_registry_import/main.ror
  tests/modules/pass/03_registry_import/demo_math.ror
  tests/modules/fail/01_cycle_import/a.ror
  tests/modules/fail/01_cycle_import/b.ror
  tests/modules/fail/01_cycle_import/c.ror
  tests/modules/fail/02_private_access/main.ror
  tests/modules/fail/02_private_access/main_without_use.ror
  tests/modules/fail/02_private_access/priv_mod.ror
  tests/modules/fail/03_hash_mismatch/main.ror
  tests/modules/fail/03_hash_mismatch/rorn.lock.json
)
for path in "${required[@]}"; do
  if [[ ! -s "${path}" ]]; then
    echo "ERROR: Missing or empty Phase 35 input: ${path}" >&2
    exit 1
  fi
done

if find .github/workflows -maxdepth 1 -type f \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) -print -quit | grep -q .; then
  echo "ERROR: Phase 35 must use the consolidated CI workflow." >&2
  exit 1
fi
if [[ -e scripts/build_phase35.sh ]]; then
  echo "ERROR: Phase 35 must use scripts/build_phase.sh." >&2
  exit 1
fi

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool registry_local/index.json >/dev/null
  python3 -m json.tool registry_local/rorn.lock.json >/dev/null
else
  echo "WARNING: python3 missing; JSON syntax validation skipped."
fi

cargo build --offline -p rorc
RORC="${ROOT_DIR}/target/debug/rorc"
TMP_DIR="$(mktemp -d "${ROOT_DIR}/target/phase35.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT

for source in tests/modules/pass/*/main.ror; do
  "${RORC}" check "${source}"
  first="${TMP_DIR}/$(basename "$(dirname "${source}")").first.rir"
  second="${TMP_DIR}/$(basename "$(dirname "${source}")").second.rir"
  "${RORC}" build "${source}" --emit-rir "${first}"
  "${RORC}" build "${source}" --emit-rir "${second}"
  if ! cmp -s "${first}" "${second}"; then
    echo "ERROR: linked RIR is not byte-for-byte deterministic for ${source}" >&2
    exit 1
  fi
  if [[ "$(od -An -tx1 -N4 "${first}" | tr -d ' \n')" != "524f5249" ]]; then
    echo "ERROR: linked RIR has invalid RORI magic: ${source}" >&2
    exit 1
  fi
done

if command -v cc >/dev/null 2>&1; then
  expected=(42 42 42)
  index=0
  for source in tests/modules/pass/*/main.ror; do
    c_file="${TMP_DIR}/$(basename "$(dirname "${source}")").c"
    binary="${TMP_DIR}/$(basename "$(dirname "${source}")")"
    "${RORC}" emit-c "${source}" -o "${c_file}"
    cc -std=c11 -Wall -Wextra -Werror "${c_file}" -o "${binary}"
    set +e
    "${binary}"
    status=$?
    set -e
    if [[ "${status}" -ne "${expected[index]}" ]]; then
      echo "ERROR: ${source} returned ${status}, expected ${expected[index]}" >&2
      exit 1
    fi
    index=$((index + 1))
  done
else
  echo "WARNING: cc missing; generated-C execution checks skipped."
fi

check_failure() {
  local source="$1"
  local reason="$2"
  shift 2
  local output="${TMP_DIR}/failure.txt"
  if "${RORC}" check "${source}" "$@" >"${output}" 2>&1; then
    echo "ERROR: expected module failure: ${source}" >&2
    exit 1
  fi
  if ! grep -Fq "${reason}" "${output}"; then
    cat "${output}" >&2
    echo "ERROR: failure did not report '${reason}' for ${source}" >&2
    exit 1
  fi
  if grep -Eq 'panicked at|stack backtrace|thread .* panicked' "${output}"; then
    cat "${output}" >&2
    echo "ERROR: compiler panic/backtrace for ${source}" >&2
    exit 1
  fi
}

check_failure tests/modules/fail/01_cycle_import/a.ror "module import cycle detected"
check_failure tests/modules/fail/02_private_access/main.ror "private item 'secret'"
check_failure \
  tests/modules/fail/02_private_access/main_without_use.ror \
  "private item 'secret'"
check_failure \
  tests/modules/fail/03_hash_mismatch/main.ror \
  "SHA-256 mismatch" \
  --lock tests/modules/fail/03_hash_mismatch/rorn.lock.json

cargo test --offline -p rorn_compiler
echo "==> Phase 35 module verification passed."
