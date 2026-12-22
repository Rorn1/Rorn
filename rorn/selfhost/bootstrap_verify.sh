#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

SEED="selfhost/stage1_check.ror"
echo "==> Verifying Rorn Stage-1 bootstrap seed and .rir determinism"

if [[ ! -s "${SEED}" ]]; then
  echo "ERROR: Missing or empty bootstrap seed: ${SEED}" >&2
  exit 1
fi
SEED_BYTES="$(wc -c < "${SEED}" | tr -d ' ')"
echo "    OK: ${SEED} present (${SEED_BYTES} bytes)."

RORC_BIN=""
if [[ -x "target/debug/rorc" ]]; then
  RORC_BIN="target/debug/rorc"
elif [[ -x "target/release/rorc" ]]; then
  RORC_BIN="target/release/rorc"
elif command -v rorc >/dev/null 2>&1; then
  RORC_BIN="$(command -v rorc)"
elif command -v cargo >/dev/null 2>&1; then
  echo "==> Building Stage-0 rorc offline"
  cargo build --offline -p rorc
  if [[ -x "target/debug/rorc" ]]; then
    RORC_BIN="target/debug/rorc"
  fi
fi

if [[ -z "${RORC_BIN}" ]]; then
  echo "==> rorc and cargo not found; skipping live round-trip .rir determinism check"
  exit 0
fi

echo "==> Using compiler: ${RORC_BIN}"
TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/rorn_bootstrap.XXXXXX")"
trap 'rm -rf "${TMP_DIR:-}"' EXIT

"${RORC_BIN}" check "${SEED}"

OUT_A="${TMP_DIR}/stage1_run1.rir"
OUT_B="${TMP_DIR}/stage1_run2.rir"
STRIP_A="${TMP_DIR}/stage1_strip1.rir"
STRIP_B="${TMP_DIR}/stage1_strip2.rir"

"${RORC_BIN}" build "${SEED}" -o "${OUT_A}"
"${RORC_BIN}" build "${SEED}" -o "${OUT_B}"
cmp -s "${OUT_A}" "${OUT_B}" || {
  echo "ERROR: Non-deterministic default .rir output between run 1 and run 2!" >&2
  exit 1
}

"${RORC_BIN}" build "${SEED}" -o "${STRIP_A}" --strip
"${RORC_BIN}" build "${SEED}" -o "${STRIP_B}" --strip
cmp -s "${STRIP_A}" "${STRIP_B}" || {
  echo "ERROR: Non-deterministic stripped .rir output between run 1 and run 2!" >&2
  exit 1
}

MAGIC_HEX="$(od -An -tx1 -N4 "${OUT_A}" | tr -d ' \n')"
if [[ "${MAGIC_HEX}" != "524f5249" ]]; then
  echo "ERROR: Unexpected .rir magic header '${MAGIC_HEX}' (expected 524f5249 'RORI')" >&2
  exit 1
fi

DEFAULT_BYTES="$(wc -c < "${OUT_A}" | tr -d ' ')"
STRIP_BYTES="$(wc -c < "${STRIP_A}" | tr -d ' ')"
echo "    OK: .rir default reproducible (${DEFAULT_BYTES} bytes), stripped reproducible (${STRIP_BYTES} bytes), magic RORI."

if command -v sha256sum >/dev/null 2>&1; then
  echo "    SHA-256 (default) : $(sha256sum "${OUT_A}" | awk '{print $1}')"
  echo "    SHA-256 (stripped): $(sha256sum "${STRIP_A}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  echo "    SHA-256 (default) : $(shasum -a 256 "${OUT_A}" | awk '{print $1}')"
  echo "    SHA-256 (stripped): $(shasum -a 256 "${STRIP_A}" | awk '{print $1}')"
fi

echo "==> Rorn bootstrap determinism verification completed."
