#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
cd "${ROOT_DIR}"

echo "==> Rorn Phase 5 Benchmark Runner (offline)"
echo "==> Host / OS Profile"
echo "    os: $(uname -s) $(uname -r)"
echo "    arch: $(uname -m)"
if command -v nproc >/dev/null 2>&1; then
  echo "    cpu_cores: $(nproc)"
elif command -v sysctl >/dev/null 2>&1; then
  echo "    cpu_cores: $(sysctl -n hw.ncpu 2>/dev/null || echo unknown)"
fi

if [[ -r /proc/meminfo ]]; then
  MEM_TOTAL="$(awk '/^MemTotal:/ {print $2 " " $3}' /proc/meminfo)"
  echo "    mem_total: ${MEM_TOTAL}"
fi

if command -v /usr/bin/time >/dev/null 2>&1; then
  echo "    rss_timer: /usr/bin/time available"
else
  echo "    rss_timer: not installed (peak RSS measurement unavailable)"
fi

echo "==> Artifact Sizes for examples/hello.ror"
if [[ -f examples/hello.ror ]]; then
  ROR_BYTES="$(wc -c < examples/hello.ror | tr -d ' ')"
  echo "    examples/hello.ror: ${ROR_BYTES} bytes"
fi

RORC_BIN=""
if [[ -x target/release/rorc ]]; then
  RORC_BIN="target/release/rorc"
elif [[ -x target/debug/rorc ]]; then
  RORC_BIN="target/debug/rorc"
fi

if [[ -n "${RORC_BIN}" ]]; then
  mkdir -p target/bench
  echo "==> Measuring via ${RORC_BIN}"
  "${RORC_BIN}" build examples/hello.ror -o target/bench/hello.rir
  "${RORC_BIN}" build examples/hello.ror -o target/bench/hello.stripped.rir --strip
  "${RORC_BIN}" emit-c examples/hello.ror -o target/bench/out.c
  if command -v /usr/bin/time >/dev/null 2>&1; then
    echo "==> Cold-start & peak RSS sample (rorc check)"
    /usr/bin/time -f "    max_rss_kb=%M elapsed_sec=%e" "${RORC_BIN}" check examples/hello.ror
  fi
else
  echo "    rorc binary not built yet; skipping CLI timing/size emission."
fi

if command -v cargo >/dev/null 2>&1; then
  echo "==> Running cargo test --offline on rorn/bench"
  cargo test --offline --manifest-path bench/Cargo.toml -- --nocapture
else
  echo "==> cargo not found; skipping Rust benchmark harness tests."
fi

echo "==> Benchmark run complete. Record outputs against bench/profiles/baseline_contract.json."
