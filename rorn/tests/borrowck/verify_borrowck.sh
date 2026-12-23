#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

required=(
  compiler/src/borrowck.rs
  compiler/src/concurrency.rs
  runtime/core/src/channel.rs
  runtime/core/src/arena.rs
  tests/borrowck/pass/01_move_and_drop.ror
  tests/borrowck/pass/02_scoped_borrows.ror
  tests/borrowck/pass/03_arena_scope.ror
  tests/borrowck/pass/04_channel_ping.ror
  tests/borrowck/fail/01_use_after_move.ror
  tests/borrowck/fail/02_aliasing_mut_ref.ror
  tests/borrowck/fail/03_non_send_across_task.ror
)
for file in "${required[@]}"; do
  if [[ ! -s "${file}" ]]; then
    echo "ERROR [borrowck]: Missing or empty required file: ${file}" >&2
    exit 1
  fi
done

cargo build --offline -p rorc -p rorn_compiler -p rorn_runtime
RORC="${ROOT_DIR}/target/debug/rorc"
mkdir -p target
TEMP_DIR="$(mktemp -d "${ROOT_DIR}/target/phase36.XXXXXX")"
trap 'rm -f "${TEMP_DIR}/01_move_and_drop.c" "${TEMP_DIR}/01_move_and_drop" "${TEMP_DIR}/03_arena_scope.c" "${TEMP_DIR}/03_arena_scope"; rmdir "${TEMP_DIR}"' EXIT

for file in tests/borrowck/pass/*.ror; do
  "${RORC}" check "${file}"
done

CC_BIN=""
for candidate in cc gcc clang; do
  if command -v "${candidate}" >/dev/null 2>&1; then
    CC_BIN="${candidate}"
    break
  fi
done
if [[ -n "${CC_BIN}" ]]; then
  for case in "01_move_and_drop 0" "03_arena_scope 42"; do
    read -r name expected_exit <<<"${case}"
    "${RORC}" emit-c "tests/borrowck/pass/${name}.ror" -o "${TEMP_DIR}/${name}.c"
    "${CC_BIN}" -std=c11 -Wall -Wextra "${TEMP_DIR}/${name}.c" -o "${TEMP_DIR}/${name}"
    set +e
    "${TEMP_DIR}/${name}"
    actual_exit=$?
    set -e
    if [[ "${actual_exit}" -ne "${expected_exit}" ]]; then
      echo "ERROR [borrowck]: ${name} returned ${actual_exit}, expected ${expected_exit}." >&2
      exit 1
    fi
  done
else
  echo "WARN [borrowck]: no C compiler found; skipped generated-C smoke."
fi

check_failure() {
  local file="$1"
  local expected="$2"
  local output
  if output="$("${RORC}" check "${file}" 2>&1)"; then
    echo "ERROR [borrowck]: Expected ${file} to be rejected." >&2
    return 1
  fi
  if [[ "${output}" != *"${expected}"* ]]; then
    echo "ERROR [borrowck]: ${file} did not report '${expected}':" >&2
    echo "${output}" >&2
    return 1
  fi
  if [[ "${output}" == *"panicked"* || "${output}" == *"backtrace"* ]]; then
    echo "ERROR [borrowck]: compiler panicked while checking ${file}:" >&2
    echo "${output}" >&2
    return 1
  fi
  echo "OK: rejected ${file} with ${expected}"
}

check_failure tests/borrowck/fail/01_use_after_move.ror "use of moved value"
check_failure tests/borrowck/fail/02_aliasing_mut_ref.ror "overlapping shared borrow"
check_failure tests/borrowck/fail/03_non_send_across_task.ror "non-Send value"

cargo test --offline -p rorn_compiler -p rorn_runtime
echo "OK: Phase 36 ownership, concurrency, arena, and channel checks passed."
