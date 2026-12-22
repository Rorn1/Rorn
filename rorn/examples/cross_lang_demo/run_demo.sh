#!/usr/bin/env bash
set -euo pipefail

DEMO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${DEMO_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

if ! command -v cargo >/dev/null 2>&1; then
  echo "ERROR: cargo not found in PATH. Install Rust to build rorn_bridge." >&2
  exit 1
fi

C_COMPILER=""
if command -v cc >/dev/null 2>&1; then
  C_COMPILER="cc"
elif command -v gcc >/dev/null 2>&1; then
  C_COMPILER="gcc"
elif command -v clang >/dev/null 2>&1; then
  C_COMPILER="clang"
else
  echo "ERROR: No C compiler (cc/gcc/clang) found." >&2
  exit 1
fi

echo "==> Building rorn_bridge (offline)"
cargo build --offline --manifest-path bridge/Cargo.toml

mkdir -p target
echo "==> Compiling C host demo with ${C_COMPILER}"
"${C_COMPILER}" -std=c99 -Wall -Wextra -Werror \
  -I bridge/c_abi \
  examples/cross_lang_demo/host.c \
  target/debug/librorn_bridge.a \
  -lpthread -ldl -lm \
  -o target/cross_lang_host

echo "==> Running C host demo"
./target/cross_lang_host
