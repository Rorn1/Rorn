# Rorn Phase 0 — Spec & Repository Freeze

- **Freeze Version:** `v0.1.0-freeze`
- **Status:** Frozen (Foundational Contract for Phases 1–6)
- **Source Extension:** `.ror`
- **Compact IR Extension:** `.rir`
- **Growable AI Shard Extension:** `.rshard`
- **Network / Cloud Policy:** Local-first, offline-capable; zero cloud APIs, zero `.env` requirements, zero runtime downloads.

---

## 1. Frozen Scope Boundaries

### In Scope (Frozen in `v0.1.0-freeze`)
- Core lexical, syntactic, and type-token contract (`spec/grammar.ebnf`).
- Language philosophy and growth principles (`spec/RFC-0001-philosophy.md`).
- Compact binary IR header contract (`schemas/rir-header.schema.json`, magic `RORI`, version `1`, flags `0 | 1`).
- Stable C-ABI v1 calling convention, ownership rules, error codes, and host bindings (`spec/abi.md`).
- Growable AI model layout using immutable manifests + append-only `.rshard` segments (`spec/model-format.md`, `schemas/shard-manifest.schema.json`).
- Reproducible benchmarking contract (`spec/benchmarks-contract.md`).
- Canonical minimal sample (`examples/hello.ror`) and offline freeze verification script (`scripts/freeze_check.sh`).

### Out of Scope for Phase 0
- Full optimizing compiler backend (LLVM/Cranelift/native codegen).
- Dynamic tensor autograd / distributed multi-node training runtime.
- Package registry, remote fetching, or cloud telemetry.
- Breaking changes to Phase 0 contracts without a formal RFC bump (`v0.2.0` or later).

---

## 2. Phase Roadmap Anchored to This Freeze

| Phase | Milestone | Primary Frozen Dependency |
|-------|-----------|---------------------------|
| 1 | Lexer, AST, parser, `.rir` emitter, C99 transpiler, `rorc` CLI | `grammar.ebnf`, `rir-header.schema.json` |
| 2 | `.rir` VM / interpreter & optimizer (`MUL`, `DIV`, control flow) | `rir-header.schema.json`, `benchmarks-contract.md` |
| 3 | Native C-ABI runtime library & host bindings | `abi.md` |
| 4 | `.rshard` loader, `mmap` pager, manifest chain verifier | `model-format.md`, `shard-manifest.schema.json` |
| 5 | Quantized inference kernels & KV-cache memory guardrails | `model-format.md`, `benchmarks-contract.md` |
| 6 | Incremental shard appending, continual updates, regression suite | `RFC-0001-philosophy.md`, `model-format.md`, `benchmarks-contract.md` |

---

## 3. Explicit Engineering Disclaimers

1. **Source Compactness vs. Binary Size:** Short keywords (`f`, `v`, `r`) and short types (`i`, `f64`, `s`, `b`, `t`) reduce `.ror` source bytes and improve token density. Final native binary size is governed primarily by the target backend, runtime linking mode (static vs. dynamic), and libc/allocator footprint—not keyword length alone. `.rir` achieves genuine byte reduction through LEB128 varints and symbol table deduplication.
2. **Growable Shards vs. RAM & KV-Cache Bounds:** Removing pre-locked static parameter counts removes the *format* ceiling, not physical hardware limits. Appending `.rshard` files increases disk usage linearly; runtime memory remains bounded only when paired with `mmap` demand paging, quantized weights, shard eviction policies, and explicit KV-cache sequence-length caps.
3. **Apples-to-Apples Benchmarking:** Measurements comparing `.ror`, `.rir`, emitted C, and reference runtimes MUST disclose exact hardware, OS, compiler flags, quantization format, batch size, context length, and warmup policy as specified in `spec/benchmarks-contract.md`. Uncontrolled or partial comparisons are non-compliant with Phase 0.
4. **ABI Stability:** Breaking changes to struct layout, error codes, or ownership semantics in `spec/abi.md` are forbidden inside `v0.x.y` unless gated behind a new ABI version integer (`RORN_ABI_VERSION`).

---

## 4. Verification Gate

Run offline before tagging `v0.1.0-freeze`:

```bash
chmod +x scripts/freeze_check.sh
./scripts/freeze_check.sh
```
