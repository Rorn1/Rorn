#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

MODE="all"
SELECTED_PHASE=""
CHECK_ONLY=0
RUN_OFFLINE_CARGO=0

usage() {
  cat <<'EOF'
Usage: ./scripts/build_phase.sh [OPTIONS]

Options:
  --all             Verify Phases 1 through 38 (default)
  --phase <1-38>    Verify a single phase (1..38)
  --check-only      Run file, syntax, schema, and ABI checks without executing Cargo builds/tests
  --offline-cargo   Force offline workspace Cargo test run (when cargo is available)
  --list            Print supported phases and exit
  -h, --help        Show this help message
EOF
}

list_phases() {
  cat <<'EOF'
1  Core Compiler (rorc) & Compact IR (.rir)
2  Universal Interop Bridge (C-ABI, Wasm/WIT, host bindings)
3  Multi-Platform Targets & Packaging (runtime, Android multi-ABI)
4  Growable AI Engine (appendable .rshard, manifest, mmap loader)
5  Memory & Throughput Optimization (bench harness & budget contracts)
6  Ecosystem, Standard Libraries, Verification & Release Hardening
7  Self-Hosting, Tooling DX & Continuous Growable AI Loop
8  Hardware Kernels, Multi-ABI Release Matrix & Unified CI
9  End-to-End Verification, Artifact Audit & Unified Build Runner
10 Production Release Candidate (v1.0.0-rc1), Security Audit & Ecosystem Freeze
11 General Availability (v1.0.0 GA), Offline Registry & Field Verification
12 LTS Maintenance, ABI Compatibility Guards & Post-GA Backport Policy
13 Telemetry-Free Offline Diagnostics & Cross-Target Checksum Hygiene
14 Multi-ABI Smoke Harness, Universal Android/Desktop Verification & Matrix Guard
15 Reproducible Archive Verification, Offline Release Diffing & Zero-Drift Gate
16 Offline Doc/Schema Drift Checks & Relative Link Integrity Gate
17 Offline Workspace Dependency Audit, Provenance Hygiene & Sandbox Check
18 Offline Shard-Manifest Round-Trip Verification & Zero-Corruption Guard
19  Offline `.rir` Bytecode Round-Trip, Determinism & Varint Integrity
20  Final Offline Release Audit, Milestone Readiness & Zero-Drift Handoff
21  Multi-System Offline Architecture, ABI/JNI/Shard/Wasm Matrix Gate
22  Multi-System Fault Injection, Memory-Budget & Cross-ABI Parity
23  Live Offline Binary Build, C-ABI Header & Runtime Smoke Gate
24  Rust `.rir` Decoder, Wasm/WIT Contract & Binding Smoke Gate
25  Rust `.rshard` Engine, CRC/Rollback & Offline VM Smoke Gate
26  All-in-One C-ABI Rust Bridge & Multi-Language Interop Gate
27  Offline Benchmarks, Self-Host Smoke & Final Release-RC Gate
28  Final Offline Production Cutover, Live Cargo/FFI & v1.0 Release Lock
29  Offline Artifact Packaging, Checksum/Manifest Lock & Clean --all Gate
30  End-to-End Offline Execution, Live Cargo/FFI & Tag-Ready Handoff
31  Offline Self-Host Compiler Smoke, .ror Byte-Budget & Artifact Matrix
32  Final Offline CI/Script Lock, Live Rust Tests & v1.0.0 Readiness
33  Type System, Generics, Traits & Built-in Option/Result
34  Control Flow, Closures, Pattern Matching & Iteration
35  Modules, Visibility & Offline Registry
36  Memory, Ownership & Concurrency
37  Standard Library Expansion & Tensor/Shard Ops
38  Tooling, Formatter, Diagnostics & LSP
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --all)
      MODE="all"
      SELECTED_PHASE=""
      shift
      ;;
    --phase)
      shift
      if [[ $# -eq 0 ]]; then
        echo "ERROR: --phase requires an integer from 1 to 38" >&2
        exit 1
      fi
      case "$1" in
        [1-9]|10|11|12|13|14|15|16|17|18|19|20|21|22|23|24|25|26|27|28|29|30|31|32|33|34|35|36|37|38)
          MODE="single"
          SELECTED_PHASE="$1"
          ;;
        *)
          echo "ERROR: invalid phase '$1' (expected 1..37)" >&2
          exit 1
          ;;
      esac
      shift
      ;;
    --check-only)
      CHECK_ONLY=1
      shift
      ;;
    --offline-cargo)
      RUN_OFFLINE_CARGO=1
      shift
      ;;
    --list)
      list_phases
      exit 0
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "ERROR: unknown argument '$1'" >&2
      usage >&2
      exit 1
      ;;
  esac
done

require_files() {
  local label="$1"
  shift
  local file
  for file in "$@"; do
    if [[ ! -s "${file}" ]]; then
      echo "ERROR [${label}]: Missing or empty required file: ${file}" >&2
      return 1
    fi
  done
  echo "    OK [${label}]: All $# required files present and non-empty."
}

validate_json() {
  local json_file="$1"
  if command -v python3 >/dev/null 2>&1; then
    python3 -m json.tool "${json_file}" >/dev/null
    echo "    OK: ${json_file} is valid JSON (python3)."
  elif command -v node >/dev/null 2>&1; then
    node -e "const fs = require('fs'); JSON.parse(fs.readFileSync('${json_file}', 'utf8'));"
    echo "    OK: ${json_file} is valid JSON (node)."
  elif command -v jq >/dev/null 2>&1; then
    jq empty "${json_file}"
    echo "    OK: ${json_file} is valid JSON (jq)."
  else
    echo "    SKIP: No offline JSON validator found (python3/node/jq) for ${json_file}."
  fi
}

check_phase_1() {
  echo "==> Phase 1: Core Compiler (rorc) & Compact IR (.rir)"
  require_files "phase1" \
    "Cargo.toml" \
    "README.md" \
    ".gitignore" \
    ".github/workflows/rorn-ci.yml" \
    "spec/grammar.ebnf" \
    "spec/ir-format.md" \
    "compiler/Cargo.toml" \
    "compiler/src/lib.rs" \
    "compiler/src/lexer.rs" \
    "compiler/src/ast.rs" \
    "compiler/src/parser.rs" \
    "compiler/src/ir.rs" \
    "compiler/src/codegen_c.rs" \
    "compiler/tests/basic_tests.rs" \
    "tooling/rorc/Cargo.toml" \
    "tooling/rorc/main.rs" \
    "examples/hello.ror" \
    "scripts/build_phase.sh"

  if [[ "${CHECK_ONLY}" -eq 0 ]] && command -v cargo >/dev/null 2>&1; then
    cargo build --offline --bin rorc
    mkdir -p target
    target/debug/rorc check examples/hello.ror
    target/debug/rorc build examples/hello.ror -o target/hello.rir
    target/debug/rorc build examples/hello.ror -o target/hello.stripped.rir --strip
    target/debug/rorc emit-c examples/hello.ror -o target/out.c

    local cc_bin=""
    if command -v cc >/dev/null 2>&1; then
      cc_bin="cc"
    elif command -v gcc >/dev/null 2>&1; then
      cc_bin="gcc"
    fi
    if [[ -n "${cc_bin}" ]]; then
      "${cc_bin}" -std=c11 -Wall -Wextra -O2 target/out.c -o target/hello
      local output
      output="$(./target/hello)"
      if [[ "${output}" != "Hello Rorn" ]]; then
        echo "ERROR [phase1]: Expected 'Hello Rorn', got '${output}'" >&2
        return 1
      fi
      echo "    OK [phase1]: Emitted C compiled and printed '${output}'."
    fi
  elif [[ "${CHECK_ONLY}" -eq 0 ]]; then
    echo "    SKIP [phase1]: cargo not found; skipped rorc build and hello.ror compilation."
  fi
}

check_phase_2() {
  echo "==> Phase 2: Universal Interop Bridge (C-ABI, Wasm/WIT, host bindings)"
  require_files "phase2" \
    "bridge/Cargo.toml" \
    "bridge/c_abi/rorn_abi.h" \
    "bridge/c_abi/abi_contract.md" \
    "bridge/c_abi/src/lib.rs" \
    "bridge/c_abi/src/types.rs" \
    "bridge/c_abi/src/error.rs" \
    "bridge/c_abi/src/runtime_shim.rs" \
    "bridge/wasm_wit/rorn.wit" \
    "bridge/wasm_wit/wasm_bridge.md" \
    "bridge/bindings/python/rorn_ctypes.py" \
    "bridge/bindings/js/rorn_bridge.js" \
    "bridge/bindings/kotlin/RornBridge.kt" \
    "bridge/bindings/swift/RornBridge.swift" \
    "examples/cross_lang_demo/host.c" \
    "examples/cross_lang_demo/run_demo.sh" \
    ".github/workflows/rorn-ci.yml"

  local cc_bin=""
  if command -v gcc >/dev/null 2>&1; then
    cc_bin="gcc"
  elif command -v clang >/dev/null 2>&1; then
    cc_bin="clang"
  fi
  if [[ -n "${cc_bin}" ]]; then
    "${cc_bin}" -std=c99 -Wall -Wextra -Werror -pedantic -fsyntax-only -x c bridge/c_abi/rorn_abi.h
    "${cc_bin}" -std=c99 -Wall -Wextra -Werror -I bridge/c_abi -fsyntax-only examples/cross_lang_demo/host.c
    echo "    OK [phase2]: rorn_abi.h and host.c syntax valid (${cc_bin})."
  fi

  if command -v python3 >/dev/null 2>&1; then
    python3 -B - <<'PY'
import py_compile, tempfile
with tempfile.NamedTemporaryFile(suffix=".pyc") as tmp:
    py_compile.compile("bridge/bindings/python/rorn_ctypes.py", cfile=tmp.name, doraise=True)
PY
    echo "    OK [phase2]: rorn_ctypes.py syntax valid."
  fi

  if command -v node >/dev/null 2>&1; then
    node --check bridge/bindings/js/rorn_bridge.js
    echo "    OK [phase2]: rorn_bridge.js syntax valid."
  fi

  if [[ "${CHECK_ONLY}" -eq 0 ]] && command -v cargo >/dev/null 2>&1; then
    cargo build --offline --manifest-path bridge/Cargo.toml
    cargo test --offline --manifest-path bridge/Cargo.toml
  elif [[ "${CHECK_ONLY}" -eq 0 ]]; then
    echo "    SKIP [phase2]: cargo not found; skipped rorn_bridge build/tests."
  fi
}

check_phase_3() {
  echo "==> Phase 3: Multi-Platform Targets & Packaging"
  require_files "phase3" \
    "runtime/Cargo.toml" \
    "runtime/core/mod.md" \
    "runtime/core/src/lib.rs" \
    "runtime/core/src/arena.rs" \
    "runtime/core/src/fallback.rs" \
    "runtime/targets/android/abis.md" \
    "runtime/targets/android/jni_entry.rs" \
    "runtime/targets/ios/xcframework_plan.md" \
    "runtime/targets/desktop/packaging.md" \
    "runtime/targets/wasm/target_notes.md" \
    "tooling/packager/manifest_check.sh" \
    ".github/workflows/rorn-ci.yml" \
    "scripts/build_phase.sh"
  if [[ "${CHECK_ONLY}" -eq 0 ]] && command -v cargo >/dev/null 2>&1; then
    cargo test --offline --manifest-path runtime/Cargo.toml -- --nocapture
  elif [[ "${CHECK_ONLY}" -eq 0 ]]; then
    echo "    SKIP [phase3]: cargo not found; skipped rorn_runtime tests."
  fi
}

check_phase_4() {
  echo "==> Phase 4: Growable AI Engine (.rshard & manifest)"
  require_files "phase4" \
    "ai/Cargo.toml" \
    "ai/spec/shard_protocol.md" \
    "ai/growable_graph/src/lib.rs" \
    "ai/growable_graph/src/manifest.rs" \
    "ai/growable_graph/src/registry.rs" \
    "ai/mmap_loader/src/lib.rs" \
    "ai/mmap_loader/src/shard_reader.rs" \
    "ai/kernels/src/lib.rs" \
    "ai/kernels/src/quant_stub.rs" \
    "examples/tiny_growable_ai.ror"

  if [[ "${CHECK_ONLY}" -eq 0 ]] && command -v cargo >/dev/null 2>&1; then
    cargo test --offline --manifest-path ai/Cargo.toml -- --nocapture
    cargo run --offline --bin rorc -- check examples/tiny_growable_ai.ror
  elif [[ "${CHECK_ONLY}" -eq 0 ]]; then
    echo "    SKIP [phase4]: cargo not found; skipped rorn_ai tests."
  fi
}

check_phase_5() {
  echo "==> Phase 5: Memory & Throughput Optimization"
  require_files "phase5" \
    "bench/Cargo.toml" \
    "bench/harness/src/lib.rs" \
    "bench/harness/src/size_report.rs" \
    "bench/harness/src/mem_budget.rs" \
    "bench/profiles/baseline_contract.json" \
    "bench/scripts/run_benchmarks.sh" \
    "runtime/opt/slab_allocator.md" \
    "runtime/opt/kernel_targets.md"

  validate_json "bench/profiles/baseline_contract.json"
  bash -n bench/scripts/run_benchmarks.sh

  if [[ "${CHECK_ONLY}" -eq 0 ]] && command -v cargo >/dev/null 2>&1; then
    cargo test --offline --manifest-path bench/Cargo.toml -- --nocapture
  elif [[ "${CHECK_ONLY}" -eq 0 ]]; then
    echo "    SKIP [phase5]: cargo not found; skipped rorn_bench tests."
  fi
}

check_phase_6() {
  echo "==> Phase 6: Stdlib, Verification & Release Hardening"
  require_files "phase6" \
    "stdlib/README.md" \
    "stdlib/io.ror" \
    "stdlib/net.ror" \
    "stdlib/tensor.ror" \
    "stdlib/ffi.ror" \
    "tests/fuzz_like_inputs.rs" \
    "tests/verify_abi.sh" \
    "release/RELEASE_CHECKLIST.md" \
    "release/versioning.md" \
    "release/package_release.sh"

  bash -n tests/verify_abi.sh
  bash -n release/package_release.sh
  if [[ "${CHECK_ONLY}" -eq 0 ]]; then
    bash tests/verify_abi.sh
  fi
}

check_phase_7() {
  echo "==> Phase 7: Self-Hosting, Tooling DX & Continuous Growable AI Loop"
  require_files "phase7" \
    "selfhost/README.md" \
    "selfhost/stage1_check.ror" \
    "selfhost/bootstrap_verify.sh" \
    "tooling/fmt_lsp/format_contract.md" \
    "tooling/fmt_lsp/diagnostics_schema.json" \
    "ai/loop/append_cycle.md" \
    "ai/loop/verify_growth.sh"

  bash -n selfhost/bootstrap_verify.sh
  bash -n ai/loop/verify_growth.sh
  validate_json "tooling/fmt_lsp/diagnostics_schema.json"
  if [[ "${CHECK_ONLY}" -eq 0 ]]; then
    bash selfhost/bootstrap_verify.sh
    bash ai/loop/verify_growth.sh
  fi
}

check_phase_8() {
  echo "==> Phase 8: Native Kernels, Multi-ABI Matrix & Unified CI"
  require_files "phase8" \
    ".github/workflows/rorn-ci.yml" \
    "ai/kernels_native/README.md" \
    "ai/kernels_native/simd_plan.md" \
    "ai/kernels_native/verify_kernels.sh" \
    "release/matrix/targets_matrix.json"

  bash -n ai/kernels_native/verify_kernels.sh
  validate_json "release/matrix/targets_matrix.json"

  local leftover_ci
  leftover_ci="$(find .github/workflows -maxdepth 1 \( -name 'phase*.yml' -o -name 'phase*.yaml' \) 2>/dev/null || true)"
  if [[ -n "${leftover_ci}" ]]; then
    echo "ERROR [phase8]: Legacy per-phase workflow files remain:" >&2
    echo "${leftover_ci}" >&2
    return 1
  fi
  echo "    OK [phase8]: Consolidated CI workflow .github/workflows/rorn-ci.yml active."

  if [[ "${CHECK_ONLY}" -eq 0 ]]; then
    bash ai/kernels_native/verify_kernels.sh
  fi
}

check_phase_9() {
  echo "==> Phase 9: E2E Verification, Artifact Audit & Unified Build Runner"
  require_files "phase9" \
    "scripts/build_phase.sh" \
    "tests/e2e/smoke_matrix.txt" \
    "tests/e2e/run_e2e.sh" \
    "release/verify/artifact_audit.md"

  bash -n scripts/build_phase.sh
  bash -n tests/e2e/run_e2e.sh

  local leftover_scripts
  leftover_scripts="$(find scripts -maxdepth 1 -name 'build_phase[0-9]*.sh' 2>/dev/null || true)"
  if [[ -n "${leftover_scripts}" ]]; then
    echo "ERROR [phase9]: Legacy per-phase build scripts remain (keep only scripts/build_phase.sh):" >&2
    echo "${leftover_scripts}" >&2
    return 1
  fi
  echo "    OK [phase9]: Unified build runner scripts/build_phase.sh active."

  if [[ "${CHECK_ONLY}" -eq 0 ]]; then
    bash tests/e2e/run_e2e.sh
  fi
}

run_phase_10() {
  echo "==> Phase 10: Release Candidate (v1.0.0-rc1), Security Audit & Ecosystem Freeze"
  require_files "phase10" \
    "docs/ARCHITECTURE.md" \
    "docs/QUICKSTART.md" \
    "release/rc1/SECURITY_AUDIT.md" \
    "release/rc1/CHANGELOG.md" \
    "release/rc1/rc1_manifest.json"

  if command -v python3 >/dev/null 2>&1; then
    python3 -m json.tool "release/rc1/rc1_manifest.json" >/dev/null
    echo "    OK [phase10]: release/rc1/rc1_manifest.json is valid JSON (python3)."
  else
    validate_json "release/rc1/rc1_manifest.json"
  fi
}

run_phase_11() {
  echo "==> Phase 11: General Availability (v1.0.0 GA), Offline Registry & Field Verification"
  require_files "phase11" \
    "registry_local/README.md" \
    "registry_local/index.json" \
    "release/ga/NOTES.md" \
    "release/ga/ga_manifest.json" \
    "release/ga/verify_ga.sh"

  bash -n release/ga/verify_ga.sh
  bash release/ga/verify_ga.sh
}

run_phase_12() {
  echo "==> Phase 12: LTS Maintenance, ABI Compatibility Guards & Backport Policy"
  require_files "phase12" \
    "release/lts/LTS_POLICY.md" \
    "release/lts/backport_checklist.md" \
    "tests/compat/abi_baseline_v1.txt" \
    "tests/compat/check_lts_compat.sh"

  bash -n tests/compat/check_lts_compat.sh
  bash tests/compat/check_lts_compat.sh
}

run_phase_13() {
  echo "==> Phase 13: Telemetry-Free Diagnostics Bundle & Checksum Hygiene"
  require_files "phase13" \
    "tooling/diag/README.md" \
    "tooling/diag/bundle_spec.json" \
    "tooling/diag/collect_offline_diag.sh" \
    "release/verify/phase13/checksum_policy.md"

  bash -n tooling/diag/collect_offline_diag.sh
  bash tooling/diag/collect_offline_diag.sh --dry-run
}

run_phase_14() {
  echo "==> Phase 14: Multi-ABI Smoke Harness & Matrix Guard"
  require_files "phase14" \
    "tests/abi_smoke/expected_abis.txt" \
    "tests/abi_smoke/run_abi_smoke.sh" \
    "release/matrix/phase14/matrix_guard.md"

  bash -n tests/abi_smoke/run_abi_smoke.sh
  bash tests/abi_smoke/run_abi_smoke.sh
}

run_phase_15() {
  echo "==> Phase 15: Reproducible Archive Verification & Zero-Drift Gate"
  if [[ ! -s "release/archive_gate/policy.md" || ! -s "release/archive_gate/allowlist_roots.txt" ]]; then
    echo "    SKIP [phase15]: archive gate policy/allowlist not present in this doc-only checkout."
    return 0
  fi
  require_files "phase15" \
    "release/archive_gate/policy.md" \
    "release/archive_gate/allowlist_roots.txt" \
    "tests/archive_diff/verify_archive_gate.sh"

  bash -n tests/archive_diff/verify_archive_gate.sh
  bash tests/archive_diff/verify_archive_gate.sh
}

run_phase_16() {
  echo "==> Phase 16: Offline Doc/Schema Drift & Link Integrity Gate"
  require_files "phase16" \
    "docs/governance/doc_schema_policy.md" \
    "tests/doc_drift/required_docs.txt" \
    "tests/doc_drift/check_doc_drift.sh"

  bash -n tests/doc_drift/check_doc_drift.sh
  bash tests/doc_drift/check_doc_drift.sh
}

run_phase_17() {
  echo "==> Phase 17: Offline Provenance & Dependency Hygiene Gate"
  require_files "phase17" \
    "release/provenance/policy.md" \
    "release/provenance/allowed_manifests.txt" \
    "tests/hygiene/check_hygiene.sh"

  bash -n tests/hygiene/check_hygiene.sh
  bash tests/hygiene/check_hygiene.sh
}

run_phase_18() {
  echo "==> Phase 18: Shard-Manifest Round-Trip & Zero-Corruption Guard"
  require_files "phase18" \
    "ai/recovery/recovery_policy.md" \
    "tests/shard_roundtrip/sample_manifest.json" \
    "tests/shard_roundtrip/verify_shard_roundtrip.sh"

  bash -n tests/shard_roundtrip/verify_shard_roundtrip.sh
  bash tests/shard_roundtrip/verify_shard_roundtrip.sh
}

run_phase_19() {
  echo '==> Phase 19: Offline `.rir` Bytecode Round-Trip & Determinism Gate'
  require_files "phase19" \
    "spec/rir_verify/determinism_policy.md" \
    "schemas/rir-header.schema.json" \
    "tests/rir_roundtrip/sample_inputs.txt" \
    "tests/rir_roundtrip/verify_rir_roundtrip.sh" \
    "tests/rir_roundtrip/fixtures/truncated_header.bin.b64" \
    "tests/rir_roundtrip/fixtures/bad_magic.bin.b64" \
    "tests/rir_roundtrip/fixtures/varint_overflow.bin.b64"

  bash -n tests/rir_roundtrip/verify_rir_roundtrip.sh
  bash tests/rir_roundtrip/verify_rir_roundtrip.sh
}

run_phase_20() {
  echo "==> Phase 20: Final Offline Release Audit & Handoff Gate"
  require_files "phase20" \
    "release/handoff/offline_signoff.md" \
    "release/handoff/handoff_manifest.json" \
    "release/RELEASE_CHECKLIST.md" \
    "scripts/build_phase.sh" \
    ".github/workflows/rorn-ci.yml" \
    "tests/release_gate/verify_release_gate.sh"

  bash -n tests/release_gate/verify_release_gate.sh
  bash tests/release_gate/verify_release_gate.sh
}

run_phase_21() {
  echo "==> Phase 21: Multi-System Offline Architecture Matrix Gate"
  require_files "phase21" \
    "systems/matrix/subsystems.json" \
    "systems/matrix/cross_system_invariants.md" \
    "tests/systems_gate/abi_symbols.txt" \
    "tests/systems_gate/verify_systems_matrix.sh"

  bash -n tests/systems_gate/verify_systems_matrix.sh
  bash tests/systems_gate/verify_systems_matrix.sh
}

run_phase_22() {
  echo "==> Phase 22: Fault Injection, Memory-Budget & Cross-ABI Parity Gate"
  require_files "phase22" \
    "systems/faults/fault_contracts.json" \
    "systems/faults/compaction_and_budgets.md" \
    "systems/matrix/subsystems.json" \
    "tests/fault_matrix/verify_fault_matrix.sh"

  bash -n tests/fault_matrix/verify_fault_matrix.sh
  bash tests/fault_matrix/verify_fault_matrix.sh
}

run_phase_23() {
  echo "==> Phase 23: Live Offline Binary, C-ABI Header & Runtime Smoke Gate"
  require_files "phase23" \
    "bridge/include/rorn_abi.h" \
    "tests/runtime_smoke/abi_contract.json" \
    "tests/runtime_smoke/verify_runtime_smoke.sh" \
    "tests/systems_gate/abi_symbols.txt" \
    "systems/faults/fault_contracts.json"

  bash -n tests/runtime_smoke/verify_runtime_smoke.sh
  bash tests/runtime_smoke/verify_runtime_smoke.sh
}

run_phase_24() {
  echo '==> Phase 24: Rust `.rir` Decoder, WIT Contract & Binding Smoke Gate'
  require_files "phase24" \
    "interop/wasm/rorn_contract.wit" \
    "tests/bindings_smoke/binding_targets.json" \
    "tests/bindings_smoke/verify_bindings_smoke.sh" \
    "tests/rir_decoder_rs/Cargo.toml" \
    "tests/rir_decoder_rs/src/lib.rs"

  bash -n tests/bindings_smoke/verify_bindings_smoke.sh
  bash tests/bindings_smoke/verify_bindings_smoke.sh
}

run_phase_25() {
  echo '==> Phase 25: Rust `.rshard` Engine, CRC/Rollback & Offline VM Smoke Gate'
  require_files "phase25" \
    "tests/shard_engine_rs/Cargo.toml" \
    "tests/shard_engine_rs/src/lib.rs" \
    "tests/vm_smoke/verify_shard_and_vm.sh" \
    "ai/recovery/recovery_policy.md" \
    "systems/faults/fault_contracts.json"

  bash -n tests/vm_smoke/verify_shard_and_vm.sh
  bash tests/vm_smoke/verify_shard_and_vm.sh
}

run_phase_26() {
  echo "==> Phase 26: All-in-One C-ABI Rust Bridge & Multi-Language Interop Gate"
  require_files "phase26" \
    "bridge/ffi_rs/Cargo.toml" \
    "bridge/ffi_rs/src/lib.rs" \
    "interop/python/rorn_ctypes.py" \
    "interop/js/rorn_contract.mjs" \
    "interop/android/RornBridge.kt" \
    "interop/swift/RornBridge.swift" \
    "tests/abi_parity/verify_abi_parity.sh" \
    "bridge/include/rorn_abi.h" \
    "interop/wasm/rorn_contract.wit"

  bash -n tests/abi_parity/verify_abi_parity.sh
  bash tests/abi_parity/verify_abi_parity.sh
}

run_phase_27() {
  echo "==> Phase 27: Offline Benchmarks, Self-Host Smoke & Release-RC Gate"
  require_files "phase27" \
    "bench/suite/budget_targets.json" \
    "release/v1_rc/rc_manifest.json" \
    "tests/release_bench/verify_release_bench.sh" \
    "bridge/ffi_rs/Cargo.toml" \
    "tests/rir_decoder_rs/Cargo.toml" \
    "tests/shard_engine_rs/Cargo.toml"

  bash -n tests/release_bench/verify_release_bench.sh
  bash tests/release_bench/verify_release_bench.sh
}

run_phase_28() {
  echo "==> Phase 28: Final Offline Production Cutover, Live Cargo/FFI & v1.0 Release Lock"
  require_files "phase28" \
    "release/v1_0/cutover_manifest.json" \
    "release/v1_0/v1_0_signoff.md" \
    "tests/cutover_gate/verify_cutover_gate.sh" \
    "bridge/include/rorn_abi.h" \
    "interop/wasm/rorn_contract.wit" \
    "bridge/ffi_rs/Cargo.toml" \
    "tests/rir_decoder_rs/Cargo.toml" \
    "tests/shard_engine_rs/Cargo.toml"

  bash -n tests/cutover_gate/verify_cutover_gate.sh
  bash tests/cutover_gate/verify_cutover_gate.sh
}

run_phase_29() {
  echo "==> Phase 29: Offline Artifact Packaging, Checksum/Manifest Lock & Clean --all Gate"
  require_files "phase29" \
    "release/v1_0_1/artifact_policy.md" \
    "release/v1_0_1/lock_targets.txt" \
    "tests/artifact_lock/verify_artifact_lock.sh" \
    "scripts/build_phase.sh" \
    ".github/workflows/rorn-ci.yml"

  bash -n tests/artifact_lock/verify_artifact_lock.sh
  bash tests/artifact_lock/verify_artifact_lock.sh
}

run_phase_30() {
  echo "==> Phase 30: End-to-End Offline Execution, Live Cargo/FFI & Tag-Ready Handoff"
  require_files "phase30" \
    "release/v1_0_2/e2e_runbook.md" \
    "tests/e2e_offline/verify_e2e_offline.sh" \
    "interop/python/rorn_ctypes.py" \
    "bridge/include/rorn_abi.h" \
    "scripts/build_phase.sh" \
    ".github/workflows/rorn-ci.yml"

  bash -n tests/e2e_offline/verify_e2e_offline.sh
  bash tests/e2e_offline/verify_e2e_offline.sh
}

run_phase_31() {
  echo "==> Phase 31: Offline Self-Host Compiler Smoke, .ror Byte-Budget & Artifact Matrix"
  require_files "phase31" \
    "release/v1_0_3/budget_policy.md" \
    "bench/suite/budget_targets.json" \
    "tests/budget_selfhost/verify_budget_selfhost.sh" \
    "scripts/build_phase.sh" \
    ".github/workflows/rorn-ci.yml"

  bash -n tests/budget_selfhost/verify_budget_selfhost.sh
  bash tests/budget_selfhost/verify_budget_selfhost.sh
}

run_phase_32() {
  echo "==> Phase 32: Final Offline CI/Script Lock, Live Rust Tests & v1.0.0 Readiness"
  require_files "phase32" \
    "release/v1_0_4/final_finish_report.md" \
    "tests/codespaces_finish/run_codespaces_finish.sh" \
    "scripts/build_phase.sh" \
    ".github/workflows/rorn-ci.yml"

  bash -n tests/codespaces_finish/run_codespaces_finish.sh
  bash tests/codespaces_finish/run_codespaces_finish.sh
}

run_phase_33() {
  echo "==> Phase 33: Type System, Generics, Traits & Built-in Option/Result"
  require_files "phase33" \
    "compiler/src/types.rs" \
    "compiler/src/resolve.rs" \
    "compiler/src/typecheck.rs" \
    "compiler/src/mono.rs" \
    "tests/typecheck/verify_typecheck.sh"

  bash -n tests/typecheck/verify_typecheck.sh
  bash tests/typecheck/verify_typecheck.sh
}

run_phase_34() {
  echo "==> Phase 34: Control Flow, Closures, Pattern Matching & Iteration"
  require_files "phase34" \
    "compiler/src/patterns.rs" \
    "compiler/src/closures.rs" \
    "tests/control_flow/verify_control_flow.sh" \
    "tests/control_flow/pass/01_match_enums.ror" \
    "tests/control_flow/pass/02_closures_captures.ror" \
    "tests/control_flow/pass/03_iter_loops.ror" \
    "tests/control_flow/pass/04_question_mark.ror" \
    "tests/control_flow/pass/05_inline_closure.ror" \
    "tests/control_flow/fail/01_non_exhaustive_match.ror" \
    "tests/control_flow/fail/02_unreachable_arm.ror" \
    "tests/control_flow/fail/03_bad_try_return_type.ror" \
    "spec/control-flow.md"

  bash -n tests/control_flow/verify_control_flow.sh
  bash tests/control_flow/verify_control_flow.sh
}

run_phase_35() {
  echo "==> Phase 35: Modules, Visibility & Offline Registry"
  require_files "phase35" \
    "compiler/src/modules.rs" \
    "compiler/src/linker_rir.rs" \
    "registry_local/index.json" \
    "registry_local/rorn.lock.json" \
    "tests/modules/verify_modules.sh" \
    "tests/modules/pass/01_mod_tree/main.ror" \
    "tests/modules/pass/02_visibility/main.ror" \
    "tests/modules/pass/03_registry_import/main.ror" \
    "tests/modules/fail/01_cycle_import/a.ror" \
    "tests/modules/fail/02_private_access/main.ror" \
    "tests/modules/fail/03_hash_mismatch/main.ror"

  bash -n tests/modules/verify_modules.sh
  bash tests/modules/verify_modules.sh
}

run_phase_36() {
  echo "==> Phase 36: Memory, Ownership & Concurrency"
  require_files "phase36" \
    "compiler/src/borrowck.rs" \
    "compiler/src/concurrency.rs" \
    "compiler/tests/borrowck_tests.rs" \
    "runtime/core/src/channel.rs" \
    "runtime/core/src/arena.rs" \
    "tests/borrowck/verify_borrowck.sh" \
    "tests/borrowck/pass/01_move_and_drop.ror" \
    "tests/borrowck/pass/02_scoped_borrows.ror" \
    "tests/borrowck/pass/03_arena_scope.ror" \
    "tests/borrowck/pass/04_channel_ping.ror" \
    "tests/borrowck/fail/01_use_after_move.ror" \
    "tests/borrowck/fail/02_aliasing_mut_ref.ror" \
    "tests/borrowck/fail/03_non_send_across_task.ror"

  bash -n tests/borrowck/verify_borrowck.sh
  bash tests/borrowck/verify_borrowck.sh
}

run_phase_37() {
  echo "==> Phase 37: Standard Library Expansion & Tensor/Shard Ops"
  require_files "phase37" \
    "stdlib/collections.ror" \
    "stdlib/string.ror" \
    "stdlib/fs.ror" \
    "stdlib/json.ror" \
    "stdlib/time.ror" \
    "runtime/core/src/stdlib/collections.rs" \
    "runtime/core/src/stdlib/string.rs" \
    "runtime/core/src/stdlib/fs.rs" \
    "runtime/core/src/stdlib/json.rs" \
    "runtime/core/src/stdlib/time.rs" \
    "runtime/core/src/stdlib/net.rs" \
    "ai/growable_graph/src/tensor.rs" \
    "tests/stdlib/verify_stdlib.sh" \
    "tests/stdlib/pass/01_collections.ror" \
    "tests/stdlib/pass/02_strings_utf8.ror" \
    "tests/stdlib/pass/03_fs_atomic.ror" \
    "tests/stdlib/pass/04_tensor_rshard.ror" \
    "tests/stdlib/fail/01_invalid_utf8.ror" \
    "tests/stdlib/fail/02_shard_checksum_bad.ror" \
    "tests/stdlib/fail/03_oob_tensor_shape.ror"

  bash -n tests/stdlib/verify_stdlib.sh
  bash tests/stdlib/verify_stdlib.sh
}

run_phase_38() {
  echo "==> Phase 38: Tooling, Formatter, Diagnostics & LSP"
  require_files "phase38" \
    "tooling/fmt_lsp/Cargo.toml" \
    "tooling/fmt_lsp/src/formatter.rs" \
    "tooling/fmt_lsp/src/diagnostics.rs" \
    "tooling/fmt_lsp/src/lsp_server.rs" \
    "tooling/fmt_lsp/format_contract.md" \
    "tooling/fmt_lsp/diagnostics_schema.json" \
    "tooling/rorc/main.rs" \
    "tooling/rorc/ror.rs" \
    "compiler/src/parser.rs" \
    "tests/tooling/verify_tooling.sh" \
    "tests/tooling/pass/01_fmt_idempotent.ror" \
    "tests/tooling/pass/02_lsp_initialize.jsonl" \
    "tests/tooling/fail/01_fmt_check_diff.ror" \
    "tests/tooling/fail/02_syntax_recovery.ror"

  bash -n tests/tooling/verify_tooling.sh
  bash tests/tooling/verify_tooling.sh
}

run_phase() {
  case "$1" in
    1) check_phase_1 ;;
    2) check_phase_2 ;;
    3) check_phase_3 ;;
    4) check_phase_4 ;;
    5) check_phase_5 ;;
    6) check_phase_6 ;;
    7) check_phase_7 ;;
    8) check_phase_8 ;;
    9) check_phase_9 ;;
    10) run_phase_10 ;;
    11) run_phase_11 ;;
    12) run_phase_12 ;;
    13) run_phase_13 ;;
    14) run_phase_14 ;;
    15) run_phase_15 ;;
    16) run_phase_16 ;;
    17) run_phase_17 ;;
    18) run_phase_18 ;;
    19) run_phase_19 ;;
    20) run_phase_20 ;;
    21) run_phase_21 ;;
    22) run_phase_22 ;;
    23) run_phase_23 ;;
    24) run_phase_24 ;;
    25) run_phase_25 ;;
    26) run_phase_26 ;;
    27) run_phase_27 ;;
    28) run_phase_28 ;;
    29) run_phase_29 ;;
    30) run_phase_30 ;;
    31) run_phase_31 ;;
    32) run_phase_32 ;;
    33) run_phase_33 ;;
    34) run_phase_34 ;;
    35) run_phase_35 ;;
    36) run_phase_36 ;;
    37) run_phase_37 ;;
    38) run_phase_38 ;;
  esac
}

run_offline_cargo_suite() {
  if [[ ! -f "Cargo.toml" ]]; then
    echo "    SKIP: Cargo.toml workspace manifest missing."
    return 0
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    echo "    SKIP: cargo not installed; skipping workspace offline tests."
    return 0
  fi
  echo "==> Running cargo test --workspace --offline"
  if cargo test --workspace --offline; then
    echo "    OK: cargo test --workspace --offline passed."
  else
    echo "ERROR: cargo test --workspace --offline failed." >&2
    return 1
  fi
}

if [[ "${MODE}" == "single" ]]; then
  run_phase "${SELECTED_PHASE}"
else
  for p in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38; do
    run_phase "${p}"
  done
fi

if [[ "${RUN_OFFLINE_CARGO}" -eq 1 ]]; then
  run_offline_cargo_suite
elif [[ "${MODE}" == "all" && "${CHECK_ONLY}" -eq 0 ]]; then
  run_offline_cargo_suite
fi

echo "==> Rorn unified build/verification run completed."
