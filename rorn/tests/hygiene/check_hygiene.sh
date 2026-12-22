#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY_FILE="release/provenance/policy.md"
MANIFESTS_FILE="release/provenance/allowed_manifests.txt"

echo "==> Running Rorn Phase 17 Offline Provenance & Dependency Hygiene Gate"

# 1. Verify policy and allowlist exist.
for required in "${POLICY_FILE}" "${MANIFESTS_FILE}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [hygiene]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done
echo "    OK [hygiene]: policy.md and allowed_manifests.txt present."

# 2. Verify every manifest in allowed_manifests.txt exists.
ALLOWED=()
missing_manifests=0
while IFS= read -r raw_line || [[ -n "${raw_line}" ]]; do
  entry="$(printf '%s' "${raw_line}" | sed 's/#.*$//' | xargs)"
  if [[ -z "${entry}" ]]; then
    continue
  fi
  ALLOWED+=("${entry}")
  if [[ ! -s "${entry}" ]]; then
    echo "ERROR [hygiene]: Missing or empty approved Cargo manifest: ${entry}" >&2
    missing_manifests=$((missing_manifests + 1))
  fi
done < "${MANIFESTS_FILE}"

if [[ "${#ALLOWED[@]}" -eq 0 ]]; then
  echo "ERROR [hygiene]: ${MANIFESTS_FILE} listed zero manifests." >&2
  exit 1
fi
if [[ "${missing_manifests}" -ne 0 ]]; then
  echo "ERROR [hygiene]: ${missing_manifests} approved Cargo manifest(s) missing." >&2
  exit 1
fi
echo "    OK [hygiene]: All ${#ALLOWED[@]} approved Cargo manifests present."

# 3. Inspect every Cargo.toml inside rorn/ for git/registry/external dependencies.
CARGO_FILES=()
while IFS= read -r found_manifest; do
  CARGO_FILES+=("${found_manifest#./}")
done < <(find . -path ./target -prune -o -name 'Cargo.toml' -type f -print | LC_ALL=C sort)

for cf in "${CARGO_FILES[@]}"; do
  in_allowed=0
  for a in "${ALLOWED[@]}"; do
    if [[ "${cf}" == "${a}" ]]; then
      in_allowed=1
      break
    fi
  done
  if [[ "${in_allowed}" -eq 0 ]]; then
    echo "    WARN [hygiene]: Extra Cargo.toml outside allowed_manifests.txt: ${cf}"
  fi
done

if command -v python3 >/dev/null 2>&1; then
  python3 - "${CARGO_FILES[@]}" <<'PY'
import re
import sys

dep_header_re = re.compile(r'^\s*\[(?:target\.[^\]]+\.)?(?:dev-|build-)?dependencies\]\s*$')
any_header_re = re.compile(r'^\s*\[')
git_or_reg_re = re.compile(r'(?<!\w)(?:git|registry)\s*=')
path_or_ws_re = re.compile(r'(?:path\s*=\s*"[^"]+"|workspace\s*=\s*true)')

violations = []
for mf in sys.argv[1:]:
    in_deps = False
    with open(mf, "r", encoding="utf-8", errors="replace") as fh:
        for lineno, raw in enumerate(fh, 1):
            line = raw.split("#", 1)[0].strip()
            if not line:
                continue
            if git_or_reg_re.search(line):
                violations.append(f"{mf}:{lineno}: forbidden git/registry specifier -> {line}")
            if dep_header_re.match(line):
                in_deps = True
                continue
            if any_header_re.match(line):
                in_deps = False
                continue
            if in_deps and "=" in line:
                if not path_or_ws_re.search(line):
                    violations.append(f"{mf}:{lineno}: non-path/non-workspace dependency -> {line}")

if violations:
    for v in violations:
        print(f"ERROR [hygiene]: {v}", file=sys.stderr)
    sys.exit(1)
PY
else
  for cf in "${CARGO_FILES[@]}"; do
    if grep -nE '(^|[^[:alnum:]_])(git|registry)[[:space:]]*=' "${cf}" >&2; then
      echo "ERROR [hygiene]: Forbidden git/registry dependency found in ${cf}" >&2
      exit 1
    fi
  done
  echo "    WARN [hygiene]: python3 absent; ran basic grep check for git=/registry= only."
fi
echo "    OK [hygiene]: Verified ${#CARGO_FILES[@]} Cargo.toml manifest(s) contain zero external dependencies."

# 4. Fail if any committed .env file (excluding .env.example) exists inside rorn/.
env_files="$(find . -path ./target -prune -o -type f \( -name '.env' -o \( -name '.env.*' ! -name '.env.example' \) \) -print 2>/dev/null | LC_ALL=C sort || true)"
if [[ -n "${env_files}" ]]; then
  echo "ERROR [hygiene]: Forbidden .env file(s) found inside rorn/:" >&2
  echo "${env_files}" >&2
  exit 1
fi
echo "    OK [hygiene]: Zero forbidden .env files inside rorn/."

# 5. Confirm zero leftover per-phase workflow or build script files exist.
leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [hygiene]: Stray legacy workflow file(s) remain under .github/workflows/:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [hygiene]: Stray legacy build script(s) remain under scripts/:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi
echo "    OK [hygiene]: Zero leftover phase[0-9]*.yml or build_phase[0-9]*.sh files."

echo "==> Rorn Phase 17 provenance & hygiene gate passed."
