#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY_FILE="release/archive_gate/policy.md"
ALLOWLIST_FILE="release/archive_gate/allowlist_roots.txt"
PACKAGER_FILE="release/package_release.sh"
CHECKSUM_POLICY_FILE="release/verify/phase13/checksum_policy.md"

echo "==> Running Rorn Phase 15 Reproducible Archive & Zero-Drift Gate"

for required in "${POLICY_FILE}" "${ALLOWLIST_FILE}" "${PACKAGER_FILE}" "${CHECKSUM_POLICY_FILE}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [archive_gate]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done
echo "    OK [archive_gate]: policy.md, allowlist_roots.txt, package_release.sh, and checksum_policy.md present."

# Check for stray legacy per-phase workflow or build script files.
leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [archive_gate]: Stray legacy workflow file(s) found under .github/workflows/:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [archive_gate]: Stray legacy build script(s) found under scripts/:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi
echo "    OK [archive_gate]: Zero stray phase[0-9]*.yml or build_phase[0-9]*.sh files."

# Parse allowlist entries (ignore blank lines and '#' comments).
ALLOWLIST=()
missing_roots=0
while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  entry="$(printf '%s' "${raw_line}" | sed 's/#.*$//' | xargs)"
  if [[ -z "${entry}" ]]; then
    continue
  fi
  ALLOWLIST+=("${entry}")
  if [[ ! -e "${entry}" ]]; then
    echo "ERROR [archive_gate]: Allowlisted top-level entry missing inside rorn/: ${entry}" >&2
    missing_roots=$((missing_roots + 1))
  fi
done < "${ALLOWLIST_FILE}"

if [[ "${#ALLOWLIST[@]}" -eq 0 ]]; then
  echo "ERROR [archive_gate]: ${ALLOWLIST_FILE} contains zero entries." >&2
  exit 1
fi
if [[ "${missing_roots}" -ne 0 ]]; then
  echo "ERROR [archive_gate]: ${missing_roots} allowlisted top-level entry/entries missing." >&2
  exit 1
fi
echo "    OK [archive_gate]: All ${#ALLOWLIST[@]} allowlisted top-level entries exist inside rorn/."

# Report any unexpected top-level directories/files not in allowlist_roots.txt.
unexpected_count=0
shopt -s dotglob nullglob
for item in *; do
  base="${item%/}"
  found=0
  for allowed in "${ALLOWLIST[@]}"; do
    if [[ "${base}" == "${allowed}" ]]; then
      found=1
      break
    fi
  done
  if [[ "${found}" -eq 0 ]]; then
    if [[ -d "${item}" ]]; then
      echo "    WARN [archive_gate]: Unexpected top-level directory outside allowlist: ${base}/"
    else
      echo "    WARN [archive_gate]: Unexpected top-level file outside allowlist: ${base}"
    fi
    unexpected_count=$((unexpected_count + 1))
  fi
done
shopt -u dotglob nullglob

if [[ "${unexpected_count}" -eq 0 ]]; then
  echo "    OK [archive_gate]: Top-level rorn/ directory matches allowlist_roots.txt exactly."
else
  echo "    WARN [archive_gate]: ${unexpected_count} top-level entry/entries outside allowlist (review before packaging)."
fi

# Verify forbidden transient/secret artifacts are absent from repo root.
for forbidden in ".env" "target" "dist"; do
  if [[ -e "${forbidden}" ]]; then
    echo "    WARN [archive_gate]: Non-release artifact present at rorn/${forbidden} (exclude from archives)."
  fi
done

echo "==> Rorn Phase 15 archive gate verification passed."
