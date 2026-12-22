#!/bin/sh
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Checking Rorn Phase 3 runtime & packaging manifest"

REQUIRED_FILES="
runtime/Cargo.toml
runtime/core/mod.md
runtime/core/src/lib.rs
runtime/core/src/arena.rs
runtime/core/src/fallback.rs
runtime/targets/android/abis.md
runtime/targets/android/jni_entry.rs
runtime/targets/ios/xcframework_plan.md
runtime/targets/desktop/packaging.md
runtime/targets/wasm/target_notes.md
tooling/packager/manifest_check.sh
.github/workflows/phase3.yml
scripts/build_phase3.sh
"

COUNT=0
for f in ${REQUIRED_FILES}; do
  if [ ! -s "${f}" ]; then
    echo "ERROR: Missing or empty required file: ${f}" >&2
    exit 1
  fi
  COUNT=$((COUNT + 1))
done
echo "    OK: All ${COUNT} required Phase 3 files exist and are non-empty."

echo "==> Checking built binary artifacts (if present)"
FOUND=0
if [ -d target ]; then
  for artifact in \
    target/debug/librorn_runtime.so \
    target/debug/librorn_runtime.dylib \
    target/debug/rorn_runtime.dll \
    target/debug/librorn_runtime.a \
    target/release/librorn_runtime.so \
    target/release/librorn_runtime.dylib \
    target/release/rorn_runtime.dll \
    target/release/librorn_runtime.a \
    target/wasm32-unknown-unknown/release/rorn_runtime.wasm \
    target/wasm32-wasip1/release/rorn_runtime.wasm \
    target/debug/rorc \
    target/release/rorc; do
    if [ -f "${artifact}" ]; then
      SIZE="$(wc -c < "${artifact}" | tr -d ' ')"
      echo "    ${artifact}: ${SIZE} bytes"
      FOUND=$((FOUND + 1))
    fi
  done
fi

if [ "${FOUND}" -eq 0 ]; then
  echo "    No compiled binary artifacts present yet (run cargo build --offline to produce them)."
fi

echo "==> Phase 3 manifest check PASSED."
