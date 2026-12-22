#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

POLICY_FILE="ai/recovery/recovery_policy.md"
SCHEMA_FILE="schemas/shard-manifest.schema.json"
SAMPLE_FILE="tests/shard_roundtrip/sample_manifest.json"

echo "==> Running Rorn Phase 18 Shard-Manifest Round-Trip & Integrity Gate"

# 1. Verify required files exist and are non-empty.
for required in "${POLICY_FILE}" "${SCHEMA_FILE}" "${SAMPLE_FILE}"; do
  if [[ ! -s "${required}" ]]; then
    echo "ERROR [shard_roundtrip]: Missing or empty required file: ${required}" >&2
    exit 1
  fi
done
echo "    OK [shard_roundtrip]: recovery_policy.md, shard-manifest.schema.json, and sample_manifest.json present."

# 2. Validate JSON syntax and run manifest consistency checks via python3.
if command -v python3 >/dev/null 2>&1; then
  python3 -m json.tool "${SAMPLE_FILE}" >/dev/null
  python3 -m json.tool "${SCHEMA_FILE}" >/dev/null
  echo "    OK [shard_roundtrip]: JSON syntax valid for sample_manifest.json and shard-manifest.schema.json (python3)."

  python3 - "${SAMPLE_FILE}" <<'PY'
import json
import sys

manifest_path = sys.argv[1]
with open(manifest_path, "r", encoding="utf-8") as fh:
    data = json.load(fh)

for key in ("model_name", "total_params", "shards"):
    if key not in data:
        print(f"ERROR [shard_roundtrip]: Missing top-level key '{key}' in {manifest_path}", file=sys.stderr)
        sys.exit(1)

if not isinstance(data["model_name"], str) or not data["model_name"]:
    print("ERROR [shard_roundtrip]: 'model_name' must be a non-empty string", file=sys.stderr)
    sys.exit(1)

shards = data["shards"]
if not isinstance(shards, list) or len(shards) == 0:
    print("ERROR [shard_roundtrip]: 'shards' must be a non-empty list", file=sys.stderr)
    sys.exit(1)

allowed_quants = {"f32", "q8_0", "q4_0"}
seen_ids = set()
param_sum = 0

for idx, shard in enumerate(shards):
    for field in ("id", "file", "param_delta", "quant", "bytes"):
        if field not in shard:
            print(f"ERROR [shard_roundtrip]: shard[{idx}] missing field '{field}'", file=sys.stderr)
            sys.exit(1)
    sid = shard["id"]
    if not isinstance(sid, str) or not sid:
        print(f"ERROR [shard_roundtrip]: shard[{idx}] has empty/invalid id", file=sys.stderr)
        sys.exit(1)
    if sid in seen_ids:
        print(f"ERROR [shard_roundtrip]: Duplicate shard id '{sid}' detected", file=sys.stderr)
        sys.exit(1)
    seen_ids.add(sid)

    if shard["quant"] not in allowed_quants:
        print(f"ERROR [shard_roundtrip]: shard '{sid}' has unsupported quant '{shard['quant']}'", file=sys.stderr)
        sys.exit(1)

    if not isinstance(shard["param_delta"], int) or shard["param_delta"] < 0:
        print(f"ERROR [shard_roundtrip]: shard '{sid}' has invalid param_delta", file=sys.stderr)
        sys.exit(1)

    if not isinstance(shard["bytes"], int) or shard["bytes"] < 28:
        print(f"ERROR [shard_roundtrip]: shard '{sid}' byte length must be >= 28 (RSHD header)", file=sys.stderr)
        sys.exit(1)

    param_sum += shard["param_delta"]

if data["total_params"] != param_sum:
    print(
        f"ERROR [shard_roundtrip]: total_params ({data['total_params']}) != sum(param_delta) ({param_sum})",
        file=sys.stderr,
    )
    sys.exit(1)

print(
    f"    OK [shard_roundtrip]: Verified {len(shards)} unique shard(s), "
    f"total_params={data['total_params']} matches sum(param_delta)={param_sum}."
)
PY
else
  echo "    WARN [shard_roundtrip]: python3 not installed; skipped JSON syntax and consistency checks."
fi

# 3. Run offline rorn_ai tests if cargo and workspace manifest are available.
if command -v cargo >/dev/null 2>&1 && [[ -f "Cargo.toml" ]]; then
  echo "    [shard_roundtrip]: Running cargo test -p rorn_ai --offline..."
  cargo test -p rorn_ai --offline
  echo "    OK [shard_roundtrip]: cargo test -p rorn_ai --offline passed."
else
  echo "    SKIP [shard_roundtrip]: cargo not installed on this offline host; skipped rorn_ai crate tests."
fi

# 4. Confirm zero leftover per-phase workflow or build script files exist.
leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase[0-9]*.yml' -o -name 'phase[0-9]*.yaml' \) 2>/dev/null || true)"
if [[ -n "${leftover_ci}" ]]; then
  echo "ERROR [shard_roundtrip]: Stray legacy workflow file(s) remain under .github/workflows/:" >&2
  echo "${leftover_ci}" >&2
  exit 1
fi

leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
if [[ -n "${leftover_scripts}" ]]; then
  echo "ERROR [shard_roundtrip]: Stray legacy build script(s) remain under scripts/:" >&2
  echo "${leftover_scripts}" >&2
  exit 1
fi
echo "    OK [shard_roundtrip]: Zero leftover phase[0-9]*.yml or build_phase[0-9]*.sh files."

echo "==> Rorn Phase 18 shard-manifest round-trip gate passed."
