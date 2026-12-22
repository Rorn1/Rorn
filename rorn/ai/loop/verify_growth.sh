#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

PROTOCOL="ai/spec/shard_protocol.md"
MANIFEST_TOML="ai/Cargo.toml"

echo "==> Verifying Rorn growable AI append-only loop invariants"

if [[ ! -s "${PROTOCOL}" ]]; then
  echo "ERROR: Missing or empty shard protocol spec: ${PROTOCOL}" >&2
  exit 1
fi

if [[ ! -s "${MANIFEST_TOML}" ]]; then
  echo "ERROR: Missing or empty AI crate manifest: ${MANIFEST_TOML}" >&2
  exit 1
fi

REQUIRED_MARKERS=(
  "RSHD"
  "manifest.json"
  "f32"
  "q8_0"
  "q4_0"
  "0xEDB88320"
  "0x01"
  "fsync"
)

for marker in "${REQUIRED_MARKERS[@]}"; do
  if ! grep -qF "${marker}" "${PROTOCOL}"; then
    echo "ERROR: Required protocol invariant '${marker}' missing from ${PROTOCOL}" >&2
    exit 1
  fi
done
echo "    OK: ${PROTOCOL} preserves all ${#REQUIRED_MARKERS[@]} required shard invariants."

if command -v cargo >/dev/null 2>&1; then
  echo "==> Running cargo test --offline for rorn/ai"
  cargo test --offline --manifest-path "${MANIFEST_TOML}"
else
  echo "==> cargo not found; skipping offline Rust tests for rorn/ai"
fi

echo "==> Rorn growable AI loop verification completed."
