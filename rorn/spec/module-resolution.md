# Rorn Module Resolution and Offline Linking (Phase 35)

## Source modules

`mod name;` loads `name.ror` beside the declaring file, or `name/mod.ror` when the flat file is absent. Module paths are relative, are confined to the repository root, and cannot traverse outside it. A repeated module on the active depth-first load stack is a cycle and is rejected with the complete path chain.

`use name::item;` imports a module item into the crate namespace. Imported public (`pub`) and crate-visible (`pub(crate)`) declarations are accepted. Private declarations cannot be imported from another module. Modules are parsed independently and their units are linked in normalized lexicographic path order, making the resulting bytecode independent of traversal order.

## RIR linking

Linked output is encoded with the existing version-1 `.rir` format: `RORI` magic, the existing header flags, a deduplicated symbol table, and LEB128 operands. Duplicate top-level definitions are rejected with source module and line/column information. Linking uses the existing compiler encoder; no separate binary format or runtime linker is introduced.

## Local registry and lockfile

Registry imports use `use registry::package::item;`. The package must appear in both `registry_local/index.json` and `registry_local/rorn.lock.json` with the same exact version and relative path. The lockfile SHA-256 is checked against the package source before it is parsed. Paths are confined to the repository. Registry lookup is filesystem-only and never has a network fallback.

Use `rorc check <root.ror> --lock <path>` to select a lockfile. By default, the compiler uses `registry_local/rorn.lock.json`. `rorc build <root.ror> --emit-rir <out.rir>` writes the deterministic linked artifact.

## Verification consolidation

Phase 35 verification runs through `tests/modules/verify_modules.sh`, called by `scripts/build_phase.sh --phase 35` and the existing `.github/workflows/rorn-ci.yml`. No per-phase workflow or runner is permitted.
