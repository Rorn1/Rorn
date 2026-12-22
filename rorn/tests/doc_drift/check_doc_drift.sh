#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

REQUIRED_LIST="tests/doc_drift/required_docs.txt"

echo "==> Running Rorn Phase 16 Offline Doc/Schema Drift & Link Integrity Gate"

if [[ ! -s "${REQUIRED_LIST}" ]]; then
  echo "ERROR [doc_drift]: Missing or empty required list: ${REQUIRED_LIST}" >&2
  exit 1
fi

# 1. Verify every required doc/schema listed in required_docs.txt exists and is non-empty.
checked_docs=0
missing_docs=0
JSON_FILES=()
while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  entry="$(printf '%s' "${raw_line}" | sed 's/#.*$//' | xargs)"
  if [[ -z "${entry}" ]]; then
    continue
  fi
  checked_docs=$((checked_docs + 1))
  if [[ ! -s "${entry}" ]]; then
    echo "ERROR [doc_drift]: Missing or empty canonical doc/schema: ${entry}" >&2
    missing_docs=$((missing_docs + 1))
  elif [[ "${entry}" == *.json ]]; then
    JSON_FILES+=("${entry}")
  fi
done < "${REQUIRED_LIST}"

if [[ "${checked_docs}" -eq 0 ]]; then
  echo "ERROR [doc_drift]: ${REQUIRED_LIST} listed zero entries." >&2
  exit 1
fi
if [[ "${missing_docs}" -ne 0 ]]; then
  echo "ERROR [doc_drift]: ${missing_docs} canonical doc(s)/schema(s) missing or empty." >&2
  exit 1
fi
echo "    OK [doc_drift]: All ${checked_docs} canonical docs/schemas present and non-empty."

# 2. Validate JSON files in required_docs.txt and release/ via python3 -m json.tool.
while IFS= read -r rel_json; do
  already=0
  for existing in "${JSON_FILES[@]}"; do
    if [[ "${existing}" == "${rel_json}" ]]; then
      already=1
      break
    fi
  done
  if [[ "${already}" -eq 0 ]]; then
    JSON_FILES+=("${rel_json}")
  fi
done < <(find release -type f -name '*.json' 2>/dev/null | LC_ALL=C sort)

if command -v python3 >/dev/null 2>&1; then
  for jf in "${JSON_FILES[@]}"; do
    if ! python3 -m json.tool "${jf}" >/dev/null; then
      echo "ERROR [doc_drift]: Invalid JSON syntax in ${jf}" >&2
      exit 1
    fi
  done
  echo "    OK [doc_drift]: All ${#JSON_FILES[@]} JSON schema/manifest files valid (python3)."
else
  echo "    WARN [doc_drift]: python3 not installed; skipped JSON syntax validation."
fi

# 3. Scan README.md and docs/*.md for broken relative references under known rorn/ subpaths.
broken_refs=0
DOC_SCAN_FILES=("README.md")
for md in docs/*.md; do
  if [[ -f "${md}" ]]; then
    DOC_SCAN_FILES+=("${md}")
  fi
done

if command -v python3 >/dev/null 2>&1; then
  scan_output="$(python3 - "${DOC_SCAN_FILES[@]}" <<'PY'
import os
import re
import sys

pattern = re.compile(
    r'(?<![A-Za-z0-9._/-])((?:spec|schemas|release|tests|scripts|docs)/[A-Za-z0-9._/-]+\.[A-Za-z0-9]+)'
)
seen = set()
missing = []
for doc_path in sys.argv[1:]:
    with open(doc_path, "r", encoding="utf-8", errors="replace") as fh:
        for lineno, line in enumerate(fh, 1):
            for match in pattern.finditer(line):
                target = match.group(1)
                key = (doc_path, lineno, target)
                if key in seen:
                    continue
                seen.add(key)
                if not os.path.exists(target):
                    missing.append(f"{doc_path}:{lineno}: {target}")
for item in missing:
    print(item)
PY
)"
  if [[ -n "${scan_output}" ]]; then
    while IFS= read -r ref; do
      echo "    WARN [doc_drift]: Broken/stale relative reference -> ${ref}"
      broken_refs=$((broken_refs + 1))
    done <<< "${scan_output}"
    echo "    WARN [doc_drift]: Found ${broken_refs} broken/stale relative path reference(s) across ${#DOC_SCAN_FILES[@]} markdown file(s)."
  else
    echo "    OK [doc_drift]: Zero broken relative file references across ${#DOC_SCAN_FILES[@]} markdown file(s)."
  fi
else
  raw_refs="$(grep -rnIEo '(^|[^A-Za-z0-9._/-])((spec|schemas|release|tests|scripts|docs)/[A-Za-z0-9._/-]+\.[A-Za-z0-9]+)' "${DOC_SCAN_FILES[@]}" 2>/dev/null || true)"
  if [[ -n "${raw_refs}" ]]; then
    while IFS= read -r line; do
      ref="$(printf '%s' "${line}" | sed -E 's/.*((spec|schemas|release|tests|scripts|docs)\/[A-Za-z0-9._\/-]+\.[A-Za-z0-9]+)$/\1/')"
      if [[ -n "${ref}" && ! -e "${ref}" ]]; then
        echo "    WARN [doc_drift]: Broken/stale relative reference -> ${line}"
        broken_refs=$((broken_refs + 1))
      fi
    done <<< "${raw_refs}"
  fi
  echo "    OK [doc_drift]: POSIX link scan completed (${broken_refs} warning(s))."
fi

# 4. Confirm zero leftover per-phase workflow or build script files remain.
leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [doc_drift]: Stray legacy workflow file(s) remain under .github/workflows/:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [doc_drift]: Stray legacy build script(s) remain under scripts/:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi
echo "    OK [doc_drift]: Zero leftover phase[0-9]*.yml or build_phase[0-9]*.sh files."

echo "==> Rorn Phase 16 doc/schema drift gate passed."
