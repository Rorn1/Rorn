#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

HEADER="bridge/c_abi/rorn_abi.h"
BRIDGE_RS="bridge/c_abi/src/lib.rs"

echo "==> Verifying Rorn C-ABI header and exported symbol contract"

if [[ ! -s "${HEADER}" ]]; then
  echo "ERROR: Missing or empty C-ABI header: ${HEADER}" >&2
  exit 1
fi

if [[ ! -s "${BRIDGE_RS}" ]]; then
  echo "ERROR: Missing or empty Rust C-ABI bridge: ${BRIDGE_RS}" >&2
  exit 1
fi

REQUIRED_SYMBOLS=(
  "rorn_abi_version"
  "rorn_check_src"
  "rorn_compile_to_rir"
  "rorn_emit_c"
  "rorn_free_buf"
)

if ! grep -qE '^#define[[:space:]]+RORN_ABI_VERSION[[:space:]]+1u$' "${HEADER}"; then
  echo "ERROR: RORN_ABI_VERSION 1u missing in ${HEADER}" >&2
  exit 1
fi

if ! grep -qE '^pub[[:space:]]+const[[:space:]]+RORN_ABI_VERSION:[[:space:]]*u32[[:space:]]*=[[:space:]]*1;' "${BRIDGE_RS}"; then
  echo "ERROR: RORN_ABI_VERSION: u32 = 1 missing in ${BRIDGE_RS}" >&2
  exit 1
fi

for sym in "${REQUIRED_SYMBOLS[@]}"; do
  if ! grep -qE "\b${sym}[[:space:]]*\(" "${HEADER}"; then
    echo "ERROR: Missing C declaration for '${sym}' in ${HEADER}" >&2
    exit 1
  fi
  if ! grep -qE "pub[[:space:]]+extern[[:space:]]+\"C\"[[:space:]]+fn[[:space:]]+${sym}[[:space:]]*\(" "${BRIDGE_RS}"; then
    echo "ERROR: Missing Rust extern \"C\" export for '${sym}' in ${BRIDGE_RS}" >&2
    exit 1
  fi
  echo "    OK: symbol '${sym}' declared in header and exported in bridge."
done

if command -v gcc >/dev/null 2>&1; then
  gcc -std=c99 -Wall -Wextra -Werror -pedantic -fsyntax-only "${HEADER}"
  echo "    OK: ${HEADER} passed C99 strict syntax check (gcc)."
elif command -v cc >/dev/null 2>&1; then
  cc -std=c99 -Wall -Wextra -Werror -pedantic -fsyntax-only "${HEADER}"
  echo "    OK: ${HEADER} passed C99 strict syntax check (cc)."
else
  echo "    SKIP: No C compiler found for ${HEADER} syntax check."
fi

if command -v cargo >/dev/null 2>&1; then
  echo "==> Running cargo test --offline across workspace crates"
  cargo test --offline

  echo "==> Running tests/fuzz_like_inputs.rs offline against rorn_compiler"
  cargo build --offline -p rorn_compiler
  COMPILER_RLIB="target/debug/librorn_compiler.rlib"
  if [[ ! -f "${COMPILER_RLIB}" ]]; then
    COMPILER_RLIB="$(find target/debug/deps -maxdepth 1 -name 'librorn_compiler-*.rlib' | head -n 1 || true)"
  fi
  if [[ -z "${COMPILER_RLIB}" || ! -f "${COMPILER_RLIB}" ]]; then
    echo "ERROR: Could not locate built rorn_compiler .rlib" >&2
    exit 1
  fi

  TMP_BIN="$(mktemp "${TMPDIR:-/tmp}/rorn_fuzz_tests.XXXXXX")"
  trap 'rm -f "${TMP_BIN:-}"' EXIT
  rustc --test --edition 2021 tests/fuzz_like_inputs.rs \
    --extern "rorn_compiler=${COMPILER_RLIB}" \
    -L dependency=target/debug/deps \
    -o "${TMP_BIN}"
  "${TMP_BIN}"
  echo "    OK: fuzz_like_inputs.rs passed."
else
  echo "==> cargo not found; skipping offline workspace tests and fuzz_like_inputs.rs"
fi

echo "==> Rorn ABI verification completed."
