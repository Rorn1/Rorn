#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY="release/v1_0_1/artifact_policy.md"
TARGETS="release/v1_0_1/lock_targets.txt"

for required in \
  "${POLICY}" \
  "${TARGETS}" \
  "scripts/build_phase.sh" \
  ".github/workflows/rorn-ci.yml"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [artifact_lock]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done

TMP_SUMS="$(mktemp "${ROOT_DIR}/.artifact_lock.XXXXXX")"
trap 'rm -f -- "$TMP_SUMS"' EXIT
: > "${TMP_SUMS}"

echo "==> Running Rorn Phase 29 Offline Artifact-Lock & Clean-All Gate"

while IFS= read -r target || [[ -n "${target}" ]]; do
  target="${target#"${target%%[![:space:]]*}"}"
  target="${target%"${target##*[![:space:]]}"}"
  [[ -z "${target}" ]] && continue

  if [[ "${target}" == /* ]]; then
    echo "ERROR [artifact_lock]: Absolute lock target is prohibited: ${target}" >&2
    exit 1
  fi
  if [[ "${target}" == *".."* ]]; then
    echo "ERROR [artifact_lock]: Parent traversal is prohibited: ${target}" >&2
    exit 1
  fi
  if [[ ! -f "${target}" ]]; then
    echo "ERROR [artifact_lock]: Missing canonical lock target: ${target}" >&2
    exit 1
  fi

  if command -v sha256sum >/dev/null 2>&1; then
    digest="$(sha256sum "${target}" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    digest="$(shasum -a 256 "${target}" | awk '{print $1}')"
  elif command -v python3 >/dev/null 2>&1; then
    digest="$(
      python3 - "${target}" <<'PY'
import hashlib
import sys

path = sys.argv[1]
digest = hashlib.sha256()
with open(path, "rb") as stream:
    for chunk in iter(lambda: stream.read(65536), b""):
        digest.update(chunk)
print(digest.hexdigest())
PY
    )"
  else
    echo "ERROR [artifact_lock]: No SHA-256 implementation available." >&2
    exit 1
  fi

  printf '%s  %s\n' "${digest}" "${target}" >> "${TMP_SUMS}"
  printf '    SHA256 [artifact_lock]: %s  %s\n' "${digest}" "${target}"
done < "${TARGETS}"

if [[ ! -s "${TMP_SUMS}" ]]; then
  echo "ERROR [artifact_lock]: lock_targets.txt produced no digests." >&2
  exit 1
fi

for token in "29" "--all"; do
  if ! grep -nF -- "${token}" "${ROOT_DIR}/scripts/build_phase.sh" >/dev/null 2>&1; then
    echo "ERROR [artifact_lock]: scripts/build_phase.sh does not reference '${token}'" >&2
    exit 1
  fi
  if ! grep -nF -- "${token}" "${ROOT_DIR}/.github/workflows/rorn-ci.yml" >/dev/null 2>&1; then
    echo "ERROR [artifact_lock]: rorn-ci.yml does not reference '${token}'" >&2
    exit 1
  fi
done
echo "    OK [artifact_lock]: build script and CI workflow reference Phase 29 and --all."

leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [artifact_lock]: Stray legacy workflow file(s) remain:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [artifact_lock]: Stray legacy build script(s) remain:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi

env_files="$(find . -type f -name '.env' -print)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [artifact_lock]: Committed .env file(s) remain:" >&2
  echo "${env_files}" >&2
  exit 1
fi

echo "    OK [artifact_lock]: zero stray phase workflows/build scripts and zero committed .env files."
echo "==> Rorn Phase 29 offline artifact-lock and clean --all gate passed."
