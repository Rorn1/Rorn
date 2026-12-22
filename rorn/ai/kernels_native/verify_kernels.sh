#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

AI_TOML="ai/Cargo.toml"
QUANT_RS="ai/kernels/src/quant_stub.rs"

echo "==> Verifying Rorn AI native kernel specs and scalar baseline"

if [[ ! -s "${AI_TOML}" ]]; then
  echo "ERROR: Missing or empty AI crate manifest: ${AI_TOML}" >&2
  exit 1
fi

if [[ ! -s "${QUANT_RS}" ]]; then
  echo "ERROR: Missing or empty scalar quant baseline: ${QUANT_RS}" >&2
  exit 1
fi

REQUIRED_SYMBOLS=(
  "Q8_0_BLOCK_SIZE"
  "Q8_0_BLOCK_BYTES"
  "Q4_0_BLOCK_BYTES"
  "quantize_block_i8"
  "dequantize_dot_approx"
  "estimate_ram"
)

for sym in "${REQUIRED_SYMBOLS[@]}"; do
  if ! grep -qF "${sym}" "${QUANT_RS}"; then
    echo "ERROR: Expected baseline symbol '${sym}' missing from ${QUANT_RS}" >&2
    exit 1
  fi
done
echo "    OK: ${QUANT_RS} exports all ${#REQUIRED_SYMBOLS[@]} baseline symbols."

if command -v cargo >/dev/null 2>&1; then
  echo "==> Running cargo test -p rorn_ai --offline"
  cargo test -p rorn_ai --offline
else
  echo "==> cargo not found; skipping offline Rust tests for rorn_ai"
fi

echo "==> Rorn kernel verification completed."
