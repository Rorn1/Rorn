# Rorn Offline Provenance & Dependency Hygiene Policy (Phase 17)

Defines supply-chain integrity, zero-dependency, secret-prevention, and reproducible sandbox rules for the entire `rorn/` workspace.

## 1. Zero Third-Party Dependency Contract

- Every crate inside `rorn/` MUST compile strictly with the Rust standard library (`std` / `core`) and local sibling workspace crates referenced via relative `path = "..."` entries.
- **Forbidden inside any `Cargo.toml`:**
  - `git = "..."` dependencies
  - `registry = "..."` overrides or external crate index URLs
  - Crates.io version strings under `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, or `[target.*.dependencies]` (only local `path = "..."` or `workspace = true` entries are allowed)
- Builds and tests MUST run offline (`cargo build --offline`, `cargo test --offline`) without network access or vendored download caches.

## 2. Manifest Governance

The approved Cargo manifests are enumerated in `release/provenance/allowed_manifests.txt`:

- `Cargo.toml` (workspace root)
- `compiler/Cargo.toml` (`rorn_compiler`)
- `tooling/rorc/Cargo.toml` (`rorc` CLI)
- `bridge/Cargo.toml` (`rorn_bridge` C-ABI)
- `runtime/Cargo.toml` (`rorn_runtime`)
- `ai/Cargo.toml` (`rorn_ai` `.rshard` engine)
- `bench/Cargo.toml` (`rorn_bench` harness)

Adding a new crate requires updating `allowed_manifests.txt` and confirming zero external dependencies.

## 3. Secrets & Environment File Rules

- **Zero `.env` requirement:** Rorn tools, compilers, runtime libraries, and test scripts MUST NOT require `.env` files, API keys, or cloud credentials.
- **Forbidden in Git:** Committed `.env` or `.env.*` files (excluding `.env.example` templates if ever introduced) fail the hygiene gate immediately.

## 4. Reproducible Sandbox & Script Hygiene

- All build and verification inputs must live inside `rorn/` with relative paths only (no host-absolute assumptions or writable system directories outside `target/`, `dist/`, or `mktemp`).
- Executable verification scripts (`*.sh`) must carry `chmod +x` permissions and avoid modifying files outside `rorn/`.
- Keep `.github/workflows/rorn-ci.yml` as the single workflow and `scripts/build_phase.sh` as the single phase runner (zero stray `phase[0-9]*.yml` or `build_phase[0-9]*.sh` files).

## 5. Enforcement Gate

`tests/hygiene/check_hygiene.sh` executes via `./scripts/build_phase.sh --phase 17` and the `phase17-hygiene-gate` CI job in `.github/workflows/rorn-ci.yml`.
