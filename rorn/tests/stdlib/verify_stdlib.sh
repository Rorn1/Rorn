#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

required=(
  stdlib/collections.ror
  stdlib/string.ror
  stdlib/fs.ror
  stdlib/json.ror
  stdlib/time.ror
  stdlib/io.ror
  stdlib/net.ror
  stdlib/tensor.ror
  stdlib/ffi.ror
  runtime/core/src/stdlib/collections.rs
  runtime/core/src/stdlib/string.rs
  runtime/core/src/stdlib/fs.rs
  runtime/core/src/stdlib/json.rs
  runtime/core/src/stdlib/time.rs
  runtime/core/src/stdlib/net.rs
  ai/growable_graph/src/tensor.rs
  ai/mmap_loader/src/shard_reader.rs
  tests/stdlib/pass/01_collections.ror
  tests/stdlib/pass/02_strings_utf8.ror
  tests/stdlib/pass/03_fs_atomic.ror
  tests/stdlib/pass/04_tensor_rshard.ror
  tests/stdlib/fail/01_invalid_utf8.ror
  tests/stdlib/fail/02_shard_checksum_bad.ror
  tests/stdlib/fail/03_oob_tensor_shape.ror
)
for file in "${required[@]}"; do
  if [[ ! -s "${file}" ]]; then
    echo "ERROR [stdlib]: Missing or empty required file: ${file}" >&2
    exit 1
  fi
done

cargo build --offline -p rorc -p rorn_compiler -p rorn_runtime -p rorn_ai
RORC="${ROOT_DIR}/target/debug/rorc"
for file in stdlib/*.ror; do
  "${RORC}" check "${file}"
done

mkdir -p target
TEMP_DIR="$(mktemp -d "${ROOT_DIR}/target/phase37.XXXXXX")"
trap 'rm -f "${TEMP_DIR}/01_collections.c" "${TEMP_DIR}/01_collections" "${TEMP_DIR}/02_strings_utf8.c" "${TEMP_DIR}/02_strings_utf8" "${TEMP_DIR}/03_fs_atomic.c" "${TEMP_DIR}/03_fs_atomic" "${TEMP_DIR}/04_tensor_rshard.c" "${TEMP_DIR}/04_tensor_rshard"; rmdir "${TEMP_DIR}"' EXIT

CC_BIN=""
for candidate in cc gcc clang; do
  if command -v "${candidate}" >/dev/null 2>&1; then
    CC_BIN="${candidate}"
    break
  fi
done
if [[ -z "${CC_BIN}" ]]; then
  echo "ERROR [stdlib]: C compiler required to compile and run pass fixtures." >&2
  exit 1
fi

run_pass() {
  local name="$1"
  local expected="$2"
  local source="tests/stdlib/pass/${name}.ror"
  local c_file="${TEMP_DIR}/${name}.c"
  local executable="${TEMP_DIR}/${name}"
  "${RORC}" check "${source}"
  "${RORC}" emit-c "${source}" -o "${c_file}"
  "${CC_BIN}" -std=c11 -Wall -Wextra "${c_file}" -o "${executable}"
  local output
  output="$("${executable}")"
  if [[ "${output}" != "${expected}" ]]; then
    echo "ERROR [stdlib]: ${name} produced '${output}', expected '${expected}'." >&2
    return 1
  fi
  echo "OK: ${name} compiled and ran deterministically: ${output}"
}

run_pass 01_collections "collections:ok"
run_pass 02_strings_utf8 "strings:utf8:ok Rørn"
run_pass 03_fs_atomic "fs:atomic:ok"
run_pass 04_tensor_rshard "tensor:rshard:ok"

check_failure() {
  local file="$1"
  local expected="$2"
  local output
  if output="$("${RORC}" check "${file}" 2>&1)"; then
    echo "ERROR [stdlib]: Expected ${file} to be rejected." >&2
    return 1
  fi
  if [[ "${output}" != *"${expected}"* ]]; then
    echo "ERROR [stdlib]: ${file} did not report '${expected}':" >&2
    echo "${output}" >&2
    return 1
  fi
  if [[ "${output}" == *"panicked"* || "${output}" == *"backtrace"* ]]; then
    echo "ERROR [stdlib]: compiler panicked while checking ${file}:" >&2
    echo "${output}" >&2
    return 1
  fi
  echo "OK: rejected ${file} cleanly"
}

check_failure tests/stdlib/fail/01_invalid_utf8.ror "unknown escape sequence"
check_failure tests/stdlib/fail/02_shard_checksum_bad.ror "type mismatch"
check_failure tests/stdlib/fail/03_oob_tensor_shape.ror "type mismatch"

LEFTOVER_CI="$(find .github/workflows -maxdepth 1 \( -name 'phase*.yml' -o -name 'phase*.yaml' \) -print 2>/dev/null || true)"
if [[ -n "${LEFTOVER_CI}" ]]; then
  echo "ERROR [stdlib]: Per-phase workflow files remain:" >&2
  echo "${LEFTOVER_CI}" >&2
  exit 1
fi
LEFTOVER_SCRIPTS="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' -print 2>/dev/null || true)"
if [[ -n "${LEFTOVER_SCRIPTS}" ]]; then
  echo "ERROR [stdlib]: Per-phase build scripts remain:" >&2
  echo "${LEFTOVER_SCRIPTS}" >&2
  exit 1
fi

cargo test --offline -p rorn_compiler -p rorn_runtime -p rorn_ai
echo "OK: Phase 37 stdlib, UTF-8, atomic I/O, and tensor/shard checks passed."