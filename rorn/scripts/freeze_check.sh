#!/bin/sh
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Checking Rorn Phase 0 (v0.1.0-freeze) required files"

REQUIRED_FILES="
PHASE0_FREEZE.md
spec/RFC-0001-philosophy.md
spec/grammar.ebnf
spec/abi.md
spec/model-format.md
spec/benchmarks-contract.md
schemas/shard-manifest.schema.json
schemas/rir-header.schema.json
examples/hello.ror
scripts/freeze_check.sh
"

COUNT=0
for f in ${REQUIRED_FILES}; do
  if [ ! -s "${f}" ]; then
    echo "ERROR: Missing or empty required file: ${f}" >&2
    exit 1
  fi
  COUNT=$((COUNT + 1))
done
echo "    OK: All ${COUNT} required Phase 0 files exist and are non-empty."

echo "==> Validating JSON schemas offline"
validate_json() {
  file="$1"
  if command -v python3 >/dev/null 2>&1; then
    python3 -m json.tool "${file}" >/dev/null
  elif command -v node >/dev/null 2>&1; then
    node -e "const fs = require('fs'); JSON.parse(fs.readFileSync(process.argv[1], 'utf8'));" "${file}"
  elif command -v jq >/dev/null 2>&1; then
    jq empty "${file}"
  else
    echo "ERROR: No offline JSON validator found (install python3, node, or jq)." >&2
    exit 1
  fi
  echo "    OK: ${file}"
}

validate_json "schemas/shard-manifest.schema.json"
validate_json "schemas/rir-header.schema.json"

echo "==> Checking grammar and example invariants"
grep -q 'v0.1.0-freeze' PHASE0_FREEZE.md
grep -q 'f main()' examples/hello.ror
grep -q 'v msg' examples/hello.ror
grep -q 'print(msg)' examples/hello.ror
grep -q 'r 0;' examples/hello.ror
grep -q '"RORI"' schemas/rir-header.schema.json

echo "==> Phase 0 freeze check PASSED (v0.1.0-freeze)."
