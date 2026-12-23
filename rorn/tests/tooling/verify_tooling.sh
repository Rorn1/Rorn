#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

required=(
  tooling/fmt_lsp/Cargo.toml
  tooling/fmt_lsp/src/formatter.rs
  tooling/fmt_lsp/src/diagnostics.rs
  tooling/fmt_lsp/src/lsp_server.rs
  tooling/fmt_lsp/format_contract.md
  tooling/fmt_lsp/diagnostics_schema.json
  tooling/rorc/main.rs
  compiler/src/parser.rs
  tests/tooling/pass/01_fmt_idempotent.ror
  tests/tooling/pass/02_lsp_initialize.jsonl
  tests/tooling/fail/01_fmt_check_diff.ror
  tests/tooling/fail/02_syntax_recovery.ror
)
for file in "${required[@]}"; do
  if [[ ! -s "${file}" ]]; then
    echo "ERROR [tooling]: Missing or empty required file: ${file}" >&2
    exit 1
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool tooling/fmt_lsp/diagnostics_schema.json >/dev/null
else
  echo "WARNING [tooling]: python3 unavailable; skipped diagnostics schema syntax validation."
fi

cargo build --offline -p rorc -p rorn_fmt_lsp
RORC="${ROOT_DIR}/target/debug/rorc"
ROR="${ROOT_DIR}/target/debug/ror"
mkdir -p target
TEMP_DIR="$(mktemp -d "${ROOT_DIR}/target/phase38.XXXXXX")"
trap 'rm -f "${TEMP_DIR}/fmt.ror" "${TEMP_DIR}/fmt.once" "${TEMP_DIR}/fmt.out" "${TEMP_DIR}/fmt-bad.ror" "${TEMP_DIR}/fmt-bad.once" "${TEMP_DIR}/syntax-survey.ror" "${TEMP_DIR}/diagnostics.json" "${TEMP_DIR}/diagnostics.err" "${TEMP_DIR}/lsp.in" "${TEMP_DIR}/lsp.out"; rmdir "${TEMP_DIR}"' EXIT

cp tests/tooling/pass/01_fmt_idempotent.ror "${TEMP_DIR}/fmt.ror"
"${RORC}" fmt "${TEMP_DIR}/fmt.ror"
cp "${TEMP_DIR}/fmt.ror" "${TEMP_DIR}/fmt.once"
"${RORC}" fmt "${TEMP_DIR}/fmt.ror"
cmp -s "${TEMP_DIR}/fmt.once" "${TEMP_DIR}/fmt.ror"
"${RORC}" fmt --check "${TEMP_DIR}/fmt.ror"
"${ROR}" fmt --check "${TEMP_DIR}/fmt.ror"
"${RORC}" check "${TEMP_DIR}/fmt.ror"
grep -q 'Keep this comment through formatting' "${TEMP_DIR}/fmt.ror"
grep -q '; // inline keep' "${TEMP_DIR}/fmt.ror"
grep -q '"hello\\\\nworld"' "${TEMP_DIR}/fmt.ror"

for source in tests/control_flow/pass/*.ror; do
  cp "${source}" "${TEMP_DIR}/syntax-survey.ror"
  "${RORC}" fmt "${TEMP_DIR}/syntax-survey.ror" >/dev/null
  "${RORC}" check "${TEMP_DIR}/syntax-survey.ror" >/dev/null
done

cp tests/tooling/fail/01_fmt_check_diff.ror "${TEMP_DIR}/fmt-bad.ror"
cp "${TEMP_DIR}/fmt-bad.ror" "${TEMP_DIR}/fmt-bad.once"
if "${RORC}" fmt --check --diff "${TEMP_DIR}/fmt-bad.ror" >"${TEMP_DIR}/fmt.out" 2>&1; then
  echo "ERROR [tooling]: unformatted fixture passed fmt --check." >&2
  exit 1
fi
grep -q '^[-+]' "${TEMP_DIR}/fmt.out"
cmp -s "${TEMP_DIR}/fmt-bad.once" "${TEMP_DIR}/fmt-bad.ror"

"${RORC}" check tests/tooling/pass/01_fmt_idempotent.ror
"${RORC}" test tests/tooling/pass/01_fmt_idempotent.ror

if "${RORC}" check tests/tooling/fail/02_syntax_recovery.ror --diagnostics-json \
  >"${TEMP_DIR}/diagnostics.json" 2>"${TEMP_DIR}/diagnostics.err"; then
  echo "ERROR [tooling]: malformed syntax fixture unexpectedly passed." >&2
  exit 1
fi
if command -v python3 >/dev/null 2>&1; then
python3 - "${TEMP_DIR}/diagnostics.json" <<'PY'
import json
import re
import sys

with open(sys.argv[1], encoding="utf-8") as source:
    diagnostics = json.load(source)
assert len(diagnostics) == 2, diagnostics
for diagnostic in diagnostics:
    assert set(("file", "line", "col", "severity", "code", "message")) <= diagnostic.keys()
    assert diagnostic["severity"] == "error"
    assert re.fullmatch(r"RORN-[A-Z0-9-]+", diagnostic["code"])
    assert diagnostic["line"] > 0 and diagnostic["col"] > 0
    assert diagnostic["message"]
PY
else
  [[ "$(grep -o '"code":"RORN-PARSE-001"' "${TEMP_DIR}/diagnostics.json" | wc -l)" -eq 2 ]]
  echo "WARNING [tooling]: python3 unavailable; performed basic diagnostics JSON checks only."
fi
if grep -Eiq 'panicked|stack backtrace' "${TEMP_DIR}/diagnostics.err"; then
  echo "ERROR [tooling]: parser recovery panicked." >&2
  exit 1
fi

while IFS= read -r message || [[ -n "${message}" ]]; do
  [[ -z "${message}" ]] && continue
  length="$(LC_ALL=C printf '%s' "${message}" | wc -c | tr -d ' ')"
  printf 'Content-Length: %s\r\n\r\n%s' "${length}" "${message}"
done < tests/tooling/pass/02_lsp_initialize.jsonl >"${TEMP_DIR}/lsp.in"
"${RORC}" lsp <"${TEMP_DIR}/lsp.in" >"${TEMP_DIR}/lsp.out"

if command -v python3 >/dev/null 2>&1; then
python3 - "${TEMP_DIR}/lsp.out" <<'PY'
import json
import sys

with open(sys.argv[1], "rb") as source:
    data = source.read()
responses = []
while data:
    header_end = data.find(b"\r\n\r\n")
    assert header_end >= 0, data
    headers = data[:header_end].decode("ascii").split("\r\n")
    length = int(next(line.split(":", 1)[1] for line in headers if line.lower().startswith("content-length:")))
    start = header_end + 4
    body = data[start:start + length]
    assert len(body) == length
    responses.append(json.loads(body))
    data = data[start + length:]
assert any(item.get("id") == 1 and item.get("result", {}).get("capabilities", {}).get("hoverProvider") for item in responses)
assert any(item.get("id") == 2 and item.get("result") for item in responses)
assert any(item.get("id") == 3 and item.get("result") for item in responses)
completion = next(item for item in responses if item.get("id") == 4)
assert completion["result"]["items"]
diagnostics = next(item for item in responses if item.get("method") == "textDocument/publishDiagnostics")
assert diagnostics["params"]["diagnostics"] == []
changed = [item for item in responses if item.get("method") == "textDocument/publishDiagnostics"]
assert len(changed) == 2
assert len(changed[1]["params"]["diagnostics"]) == 2, changed[1]
PY
else
  grep -q '"hoverProvider":true' "${TEMP_DIR}/lsp.out"
  grep -q '"method":"textDocument/publishDiagnostics"' "${TEMP_DIR}/lsp.out"
  [[ "$(grep -o '"code":"RORN-PARSE-001"' "${TEMP_DIR}/lsp.out" | wc -l)" -eq 2 ]]
  echo "WARNING [tooling]: python3 unavailable; LSP response JSON was checked by protocol markers."
fi

cargo test --offline -p rorn_compiler -p rorn_fmt_lsp

LEFTOVER_CI="$(find .github/workflows -maxdepth 1 \( -name 'phase*.yml' -o -name 'phase*.yaml' \) -print 2>/dev/null || true)"
LEFTOVER_SCRIPTS="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' -print 2>/dev/null || true)"
if [[ -n "${LEFTOVER_CI}${LEFTOVER_SCRIPTS}" ]]; then
  echo "ERROR [tooling]: phase-specific workflow or runner found." >&2
  printf '%s\n%s\n' "${LEFTOVER_CI}" "${LEFTOVER_SCRIPTS}" >&2
  exit 1
fi

echo "OK: Phase 38 formatter, recovery diagnostics, and stdio LSP checks passed."