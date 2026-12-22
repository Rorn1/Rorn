# Rorn Standard Library (`stdlib/`)

The Rorn standard library provides minimal, offline-first module skeletons written in strict Phase 0/1 `.ror` syntax (`f`, `v`, `r`, and core types `i`, `f64`, `s`, `b`, `t`). Every `.ror` file in this directory MUST parse cleanly with `rorc check`.

## Conventions

- **Zero external downloads:** No module may fetch code, schemas, weights, or binaries over the network at compile time or runtime.
- **Zero third-party dependencies:** Host bindings route exclusively through the frozen C-ABI v1 contract (`bridge/c_abi/rorn_abi.h`) and OS standard libraries.
- **Syntax compliance:** Only keywords `f` (function), `v` (variable), `r` (return) and types `i`, `f64`, `s`, `b`, `t` are used until later grammar revisions add module imports, control flow, and float/bool literals.
- **Naming:** Functions use lowercase `snake_case` prefixed by domain where ambiguity is possible (e.g., `net_connect`, `tensor_numel`, `ffi_status_ok`). Never name variables or parameters `f`, `v`, or `r`.
- **Error conventions:** Host-facing routines return status codes aligned with `RornStatus` (`0 = OK`, `1 = ERR_NULL`, `2 = ERR_LEX`, `3 = ERR_PARSE`, `4 = ERR_IO`, `5 = ERR_INTERNAL`).

## Stability Tiers

| Module | Tier | Version | Notes |
| --- | --- | --- | --- |
| `io.ror` | `experimental` | `0.1.0` | Console and local file contract stubs backed by host runtime shims. |
| `net.ror` | `experimental` | `0.1.0` | Opt-in local/socket transport contract stubs; zero implicit network calls. |
| `tensor.ror` | `experimental` | `0.1.0` | Shape arithmetic, `q8_0` block math, and opaque `t` tensor handle signatures. |
| `ffi.ror` | `stable` | `1.0.0` (matches C-ABI v1) | Canonical `RornStatus` constants and C-ABI v1 ownership helpers. |

## Tier Definitions & Deprecation Policy

- **`stable`:** Signature and semantics follow SemVer. Breaking changes require a major version bump (see `release/versioning.md`), a documented migration path, and at least one minor release deprecation window.
- **`experimental`:** Signatures may evolve in minor `0.x` releases as `.ror` syntax gains module imports, arrays, and explicit error unions. Production embedders should pin a release tag.
- **Deprecation:** Mark deprecated functions with a leading comment `// @deprecated since X.Y.Z: use <replacement>` and retain the stub for at least one minor release before removal.
