# Rorn Documentation, Schema & Link Governance Policy (Phase 16)

Defines offline governance rules keeping Markdown documentation, JSON schemas, release manifests, and repository file paths synchronized inside `rorn/`.

## 1. Canonical Documentation & Schema Sources

Changes to language syntax, binary layouts, ABI symbols, benchmark budgets, or release artifacts MUST update the matching canonical file in the same commit:

| Domain | Canonical Source(s) |
|---|---|
| Core syntax & IR | `spec/grammar.ebnf`, `spec/ir-format.md`, `schemas/rir-header.schema.json` |
| Interop ABI | `spec/abi.md`, `bridge/c_abi/rorn_abi.h` |
| Growable AI shards | `spec/model-format.md`, `ai/spec/shard_protocol.md`, `schemas/shard-manifest.schema.json` |
| Benchmarks & budgets | `spec/benchmarks-contract.md`, `bench/profiles/baseline_contract.json` |
| Diagnostics & DX | `tooling/fmt_lsp/format_contract.md`, `tooling/fmt_lsp/diagnostics_schema.json` |
| Release manifests | `release/rc1/rc1_manifest.json`, `release/ga/ga_manifest.json`, `release/matrix/targets_matrix.json` |
| Architecture & onboarding | `README.md`, `PHASE0_FREEZE.md`, `docs/ARCHITECTURE.md`, `docs/QUICKSTART.md` |

## 2. Schema Validation Rules (100% Offline)

- Every JSON file under `schemas/`, `release/`, `tooling/fmt_lsp/`, and `bench/profiles/` MUST parse cleanly with standard offline tooling (`python3 -m json.tool`).
- Never remove or rename required schema keys on the `1.0.x` LTS line; additive optional fields require matching documentation updates.
- Never fabricate unmeasured numeric values in `bench/profiles/baseline_contract.json` (leave unmeasured fields `null`).

## 3. Relative Link & Path Hygiene

- All internal documentation links and file path references inside `README.md`, `docs/`, `spec/`, and `release/` MUST use repository-relative paths (e.g., `docs/ARCHITECTURE.md`, `schemas/rir-header.schema.json`).
- **Forbidden:** hardcoded local machine paths (`/Users/...`, `/home/...`, `C:\...`), `file://` URLs, or external CDN/badge/font downloads.
- When renaming or consolidating scripts/workflows (such as replacing `scripts/build_phase1.sh`–`build_phase8.sh` with `scripts/build_phase.sh`), update active docs and `README.md` phase counts (`--phase 1..N`) to prevent stale references.

## 4. Enforcement Gate

`tests/doc_drift/check_doc_drift.sh` runs offline via `./scripts/build_phase.sh --phase 16` and the `phase16-doc-drift` job in `.github/workflows/rorn-ci.yml`:

1. Confirms every entry in `tests/doc_drift/required_docs.txt` exists and is non-empty.
2. Validates all `*.json` files listed in `required_docs.txt` and discovered under `release/` using `python3 -m json.tool` (skipping cleanly with a warning only if `python3` is unavailable).
3. Scans `README.md` and `docs/*.md` for relative references under `spec/`, `schemas/`, `release/`, `tests/`, `scripts/`, and `docs/`, flagging any missing target path.
4. Fails if any stray `phase[0-9]*.yml` / `phase[0-9]*.yaml` or `build_phase[0-9]*.sh` file remains in `rorn/`.
