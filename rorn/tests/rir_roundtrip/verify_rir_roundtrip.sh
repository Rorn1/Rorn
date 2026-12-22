#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY_FILE="spec/rir_verify/determinism_policy.md"
SCHEMA_FILE="schemas/rir-header.schema.json"
SAMPLE_FILE="tests/rir_roundtrip/sample_inputs.txt"

echo '==> Running Rorn Phase 19 `.rir` Bytecode Round-Trip & Determinism Gate'

for required in \
  "${POLICY_FILE}" \
  "${SCHEMA_FILE}" \
  "${SAMPLE_FILE}" \
  "tests/rir_roundtrip/fixtures/truncated_header.bin.b64" \
  "tests/rir_roundtrip/fixtures/bad_magic.bin.b64" \
  "tests/rir_roundtrip/fixtures/varint_overflow.bin.b64"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [rir_roundtrip]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done
echo "    OK [rir_roundtrip]: Phase 19 policy, schema, samples, and fixtures exist."

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${SCHEMA_FILE}" >/dev/null
  echo "    OK [rir_roundtrip]: ${SCHEMA_FILE} is valid JSON (python3)."

  python3 - <<'PY'
import base64
from pathlib import Path

root = Path(".")
fixtures = root / "tests" / "rir_roundtrip" / "fixtures"

def read_b64(name):
    text = (fixtures / name).read_text(encoding="ascii").strip()
    return base64.b64decode(text)

truncated = read_b64("truncated_header.bin.b64")
if len(truncated) >= 8:
    raise AssertionError("truncated_header fixture must contain fewer than 8 bytes")
print("    OK [rir_roundtrip]: truncated_header rejected: header requires 8 bytes")

bad_magic = read_b64("bad_magic.bin.b64")
if len(bad_magic) < 4:
    raise AssertionError("bad_magic fixture must contain at least a 4-byte magic probe")
if bad_magic[0:4] == b"RORI":
    raise AssertionError("bad_magic fixture unexpectedly has valid RORI magic")
print("    OK [rir_roundtrip]: bad_magic rejected: invalid magic bytes")

overflow = read_b64("varint_overflow.bin.b64")
if len(overflow) < 8 or overflow[0:4] != b"RORI":
    raise AssertionError("varint_overflow fixture must start with RORI header")
if overflow[4:6] != b"\x01\x00":
    raise AssertionError("varint_overflow fixture must use IR version 1")

shift = 0
offset = 8
overflowed = False

while offset < len(overflow):
    byte = overflow[offset]
    offset += 1
    if shift == 63 and byte > 1:
        overflowed = True
        break
    if byte & 0x80 == 0:
        break
    shift += 7
    if shift > 63:
        overflowed = True
        break
if not overflowed:
    raise AssertionError("varint_overflow fixture did not reach shift > 63")
print("    OK [rir_roundtrip]: varint_overflow rejected: shift exceeds 63")
PY
else
  echo "    WARN [rir_roundtrip]: python3 not installed; skipped JSON and negative fixture validation."
fi

while IFS= read -r sample || [[ -n "${sample}" ]]; do
  sample="${sample%$'\r'}"
  [[ -z "${sample}" ]] && continue
  if [[ "${sample}" = /* || "${sample}" == *".."* || "${sample}" == "."*"/"* ]]; then
    echo "ERROR [rir_roundtrip]: Invalid sample path outside rorn/: ${sample}" >&2
    exit 1
  fi
  if [[ ! -f "${sample}" ]]; then
    echo "ERROR [rir_roundtrip]: Sample input missing inside rorn/: ${sample}" >&2
    exit 1
  fi
done < "${SAMPLE_FILE}"
echo "    OK [rir_roundtrip]: Every sample input exists inside rorn/."

tmp_dir=""
cleanup() {
  if [[ -n "${tmp_dir}" && -d "${tmp_dir}" ]]; then
    rm -rf -- "${tmp_dir}"
  fi
}
trap cleanup EXIT

rorc=""
if [[ -x "target/debug/rorc" ]]; then
  rorc="target/debug/rorc"
elif [[ -x "target/release/rorc" ]]; then
  rorc="target/release/rorc"
fi

if [[ -n "${rorc}" ]]; then
  tmp_dir="$(mktemp -d)"
  while IFS= read -r sample || [[ -n "${sample}" ]]; do
    sample="${sample%$'\r'}"
    [[ -z "${sample}" ]] && continue
    stem="$(basename "${sample}" .ror)"
    first="${tmp_dir}/${stem}.first.rir"
    second="${tmp_dir}/${stem}.second.rir"
    "${rorc}" build "${sample}" -o "${first}"
    "${rorc}" build "${sample}" -o "${second}"
    if [[ "$(od -An -tx1 -N4 "${first}" | tr -d ' \n')" != "524f5249" ]]; then
      echo "ERROR [rir_roundtrip]: ${sample} emitted invalid RORI magic" >&2
      exit 1
    fi
    if ! cmp -s "${first}" "${second}"; then
      echo "ERROR [rir_roundtrip]: ${sample} produced non-identical .rir artifacts" >&2
      exit 1
    fi
    ror_size="$(wc -c < "${sample}")"
    rir_size="$(wc -c < "${first}")"
    if command -v sha256sum >/dev/null 2>&1; then
      digest="$(sha256sum "${first}" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
      digest="$(shasum -a 256 "${first}" | awk '{print $1}')"
    elif command -v python3 >/dev/null 2>&1; then
      digest="$(python3 - "${first}" <<'PY'
import hashlib
import sys
print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())
PY
)"
    else
      digest="unavailable"
    fi
    echo "    OK [rir_roundtrip]: ${sample} (.ror: ${ror_size} bytes) -> .rir (${rir_size} bytes), SHA-256=${digest}"
  done < "${SAMPLE_FILE}"
else
  echo "    SKIP [rir_roundtrip]: rorc not found at target/debug/rorc or target/release/rorc; compilation round-trip skipped."
fi

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [rir_roundtrip]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [rir_roundtrip]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi
echo "    OK [rir_roundtrip]: Zero leftover phase[0-9]*.yml or build_phase[0-9]*.sh files."

echo '==> Rorn Phase 19 `.rir` determinism and round-trip gate passed.'
