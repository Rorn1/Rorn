#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${ROOT_DIR}"

required=(
  compiler/src/patterns.rs
  compiler/src/closures.rs
  tests/control_flow/pass/01_match_enums.ror
  tests/control_flow/pass/02_closures_captures.ror
  tests/control_flow/pass/03_iter_loops.ror
  tests/control_flow/pass/05_inline_closure.ror
  tests/control_flow/pass/04_question_mark.ror
  tests/control_flow/fail/01_non_exhaustive_match.ror
  tests/control_flow/fail/02_unreachable_arm.ror
  tests/control_flow/fail/03_bad_try_return_type.ror
)
for path in "${required[@]}"; do
  if [[ ! -s "${path}" ]]; then
    echo "ERROR: Missing or empty Phase 34 input: ${path}" >&2
    exit 1
  fi
done

if find .github/workflows -maxdepth 1 -type f \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) -print -quit | grep -q .; then
  echo "ERROR: Phase 34 must remain in the consolidated CI workflow." >&2
  exit 1
fi
if [[ -e scripts/build_phase34.sh ]]; then
  echo "ERROR: Phase 34 must remain in scripts/build_phase.sh." >&2
  exit 1
fi

cargo build --offline -p rorc
RORC="${ROOT_DIR}/target/debug/rorc"
if [[ ! -x "${RORC}" ]]; then
  echo "ERROR: offline build did not produce ${RORC}" >&2
  exit 1
fi

mkdir -p target
TMP_DIR="$(mktemp -d "${ROOT_DIR}/target/phase34.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT

for source in tests/control_flow/pass/*.ror; do
  "${RORC}" check "${source}"
  output="${TMP_DIR}/$(basename "${source}" .ror).rir"
  "${RORC}" build "${source}" -o "${output}"
  if [[ "$(od -An -tx1 -N4 "${output}" | tr -d ' \n')" != "524f5249" ]]; then
    echo "ERROR: invalid RORI header in ${output}" >&2
    exit 1
  fi
done

if command -v cc >/dev/null 2>&1; then
  for source in \
    tests/control_flow/pass/01_match_enums.ror \
    tests/control_flow/pass/02_closures_captures.ror \
    tests/control_flow/pass/03_iter_loops.ror \
    tests/control_flow/pass/05_inline_closure.ror
  do
    c_file="${TMP_DIR}/$(basename "${source}" .ror).c"
    binary="${TMP_DIR}/$(basename "${source}" .ror)"
    "${RORC}" emit-c "${source}" -o "${c_file}"
    cc -std=c11 -Wall -Wextra -Werror "${c_file}" -o "${binary}"
    case "$(basename "${source}")" in
      01_match_enums.ror)
        set +e
        "${binary}"
        status=$?
        set -e
        if [[ "${status}" -ne 14 ]]; then
          echo "ERROR: enum/tuple/range match returned ${status}, expected 14" >&2
          exit 1
        fi
        ;;
      02_closures_captures.ror)
        set +e
        "${binary}"
        status=$?
        set -e
        if [[ "${status}" -ne 82 ]]; then
          echo "ERROR: by-reference and moved closures returned ${status}, expected 82" >&2
          exit 1
        fi
        ;;
      03_iter_loops.ror)
        "${binary}" >"${TMP_DIR}/loops.stdout"
        printf '0\n1\n2\n3\n7\n' >"${TMP_DIR}/loops.expected"
        if ! cmp -s "${TMP_DIR}/loops.expected" "${TMP_DIR}/loops.stdout"; then
          echo "ERROR: range loop output differs from expected output" >&2
          exit 1
        fi
        ;;
      05_inline_closure.ror)
        set +e
        "${binary}"
        status=$?
        set -e
        if [[ "${status}" -ne 11 ]]; then
          echo "ERROR: inline closure returned ${status}, expected 11" >&2
          exit 1
        fi
        ;;
    esac
  done
else
  echo "WARNING: cc not installed; skipping generated-C execution smoke."
fi

for source in tests/control_flow/fail/*.ror; do
  output="${TMP_DIR}/failure.txt"
  if "${RORC}" check "${source}" >"${output}" 2>&1; then
    echo "ERROR: expected type-check failure: ${source}" >&2
    exit 1
  fi
  if ! grep -Eq 'type error at [0-9]+:[0-9]+:' "${output}"; then
    cat "${output}" >&2
    echo "ERROR: missing source-span type diagnostic for ${source}" >&2
    exit 1
  fi
  if grep -Eq 'panicked at|stack backtrace|thread .* panicked' "${output}"; then
    cat "${output}" >&2
    echo "ERROR: compiler panic/backtrace for ${source}" >&2
    exit 1
  fi
done

cargo test --offline -p rorn_compiler
echo "==> Phase 34 control-flow verification passed."