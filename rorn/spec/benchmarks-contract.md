# Rorn Benchmarking Contract (v1)

- **Freeze Version:** `v0.1.0-freeze`
- **Purpose:** Guarantee reproducible, apples-to-apples measurements across compiler phases, `.rir` encodings, C codegen outputs, and `.rshard` inference runtimes.

---

## 1. Mandatory Artifact Size Metrics

Every compiler or IR change benchmarked against `examples/hello.ror` (and future suite inputs) MUST report exact raw byte counts (uncompressed, UTF-8 / binary on disk):

| Metric | Unit | Measurement Definition |
|--------|------|------------------------|
| `ror_bytes` | bytes | Exact file size of `.ror` source (`wc -c`) |
| `rir_bytes` | bytes | Exact file size of emitted `.rir` binary IR (header + symbol table + stream) |
| `c_bytes` | bytes | Exact file size of emitted portable C (`out.c`) |
| `native_bytes` | bytes | Stripped executable size (only when a native compiler is present; state flags e.g. `-O2 -s`) |
| `compression_ratio` | ratio / % | `(ror_bytes - rir_bytes) / ror_bytes * 100` |

Do **not** conflate `.ror` source compactness with stripped native binary size. Report both separately.

---

## 2. Runtime & Inference Metrics

When Phase 2–6 runtimes are benchmarked, the following metrics are mandatory:

| Metric | Unit | Measurement Method |
|--------|------|--------------------|
| `peak_rss_bytes` | bytes (or MiB) | OS high-water mark (`getrusage(RUSAGE_SELF).ru_maxrss` / `/usr/bin/time -v` Maximum resident set size) |
| `cold_start_ms` | milliseconds | Wall-clock time from process spawn (`exec`) to first valid output or first emitted token (`CLOCK_MONOTONIC`) |
| `prefill_tok_s` | tokens/sec | Prompt tokens divided by prompt evaluation wall time |
| `decode_tok_s` | tokens/sec | Generated tokens divided by decode wall time (excluding cold start and prompt prefill) |
| `kv_cache_bytes` | bytes | Peak memory allocated strictly for KV-cache at reported context length |
| `perplexity` | scalar (float) | Negative log-likelihood exponentiated on a fixed, offline evaluation corpus |
| `accuracy_drift` | Δ scalar / Δ % | Change in evaluation accuracy or perplexity relative to the unquantized / pre-growth baseline |

---

## 3. Fairness & Disclaimers

1. **Same Environment:** Comparisons against baseline languages or runtimes MUST run on the same machine, CPU/GPU, OS kernel, and power state.
2. **Warmup & Repeats:**
   - Cold-start tests: minimum 5 fresh process invocations; report median and p95.
   - Throughput tests (`tok/s`): discard 1 warmup run, execute minimum 5 timed runs; report median, min, and max.
3. **Explicit Configuration:** Every benchmark report MUST record:
   - Git commit SHA and freeze tag (`v0.1.0-freeze` or later)
   - Compiler version and exact optimization flags
   - Quantization `dtype` and `group_size` (for `.rshard` runs)
   - Sequence/context length, batch size, thread count, and `mmap` alignment
4. **Offline Reproducibility:** Evaluation datasets for perplexity and accuracy drift MUST be versioned locally via SHA-256 checksums—never fetched silently at benchmark time.
5. **No Cherry-Picking:** If appending `.rshard` layers improves capacity but increases `cold_start_ms`, `peak_rss_bytes`, or `decode_tok_s` latency, all regressions MUST be reported alongside the gain.
