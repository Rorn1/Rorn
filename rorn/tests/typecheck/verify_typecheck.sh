#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"
trap 'rm -f "${ROOT_DIR}/target/phase33_02_generics.ror.c" "${ROOT_DIR}/target/phase33_04_option_result.ror.c" "${ROOT_DIR}/target/phase33_05_tagged_union_codegen.ror.c"' EXIT

for path in \
  compiler/src/types.rs \
  compiler/src/resolve.rs \
  compiler/src/typecheck.rs \
  compiler/src/mono.rs \
  tests/typecheck/pass/01_inference.ror \
  tests/typecheck/pass/02_generics.ror \
  tests/typecheck/pass/03_traits.ror \
  tests/typecheck/pass/04_option_result.ror \
  tests/typecheck/fail/01_type_mismatch.ror \
  tests/typecheck/fail/02_missing_trait_bound.ror \
  tests/typecheck/fail/03_arity_mismatch.ror
do
  if [[ ! -s "${path}" ]]; then
    echo "ERROR: Missing or empty Phase 33 input: ${path}" >&2
    exit 1
  fi
done

if find .github/workflows -maxdepth 1 -type f \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) -print -quit | grep -q .; then
  echo "ERROR: Phase 33 must remain in the consolidated rorn-ci.yml workflow." >&2
  exit 1
fi
if [[ -e scripts/build_phase33.sh ]]; then
  echo "ERROR: Phase 33 must remain in scripts/build_phase.sh." >&2
  exit 1
fi

cargo build --offline -p rorc
RORC="${ROOT_DIR}/target/debug/rorc"
if [[ ! -x "${RORC}" ]]; then
  echo "ERROR: offline build did not produce ${RORC}" >&2
  exit 1
fi

for path in tests/typecheck/pass/*.ror; do
  if ! "${RORC}" check "${path}"; then
    echo "ERROR: expected successful type check: ${path}" >&2
    exit 1
  fi
done

if command -v cc >/dev/null 2>&1; then
  for source in \
    tests/typecheck/pass/02_generics.ror \
    tests/typecheck/pass/04_option_result.ror \
    tests/typecheck/pass/05_tagged_union_codegen.ror
  do
    c_output="${ROOT_DIR}/target/phase33_$(basename "${source}").c"
    "${RORC}" emit-c "${source}" -o "${c_output}"
    cc -std=c11 -Wall -Wextra -Werror -Wno-unused-variable -fsyntax-only "${c_output}"
  done
else
  echo "WARNING: cc not installed; skipping monomorphized C syntax checks."
fi

for path in tests/typecheck/fail/*.ror; do
  output="$(mktemp)"
  if "${RORC}" check "${path}" >"${output}" 2>&1; then
    rm -f "${output}"
    echo "ERROR: expected type check failure: ${path}" >&2
    exit 1
  fi
  if ! grep -Eq 'type error at [0-9]+:[0-9]+:' "${output}"; then
    cat "${output}" >&2
    rm -f "${output}"
    echo "ERROR: failure did not produce a source-span diagnostic: ${path}" >&2
    exit 1
  fi
  if grep -Eq 'panicked at|stack backtrace|thread .* panicked' "${output}"; then
    cat "${output}" >&2
    rm -f "${output}"
    echo "ERROR: compiler panic/backtrace reported for ${path}" >&2
    exit 1
  fi
  rm -f "${output}"
done

cargo test --offline -p rorn_compiler
echo "==> Phase 33 type-check verification passed."