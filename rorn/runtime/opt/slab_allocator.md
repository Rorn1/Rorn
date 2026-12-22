# Slab & Arena Allocator Strategy (`runtime/opt/`)

Targets predictable, low-RAM execution on mobile (Android/iOS), desktop, and WebAssembly hosts without unbounded allocator fragmentation.

---

## 1. Size Classes & Slab Sizing
Separate allocations by lifetime rather than mixing long-lived tensors and ephemeral token buffers:

| Pool | Typical Size Class | Lifetime | Reclamation |
|------|--------------------|----------|-------------|
| **Token Scratch Arena** | 256 KiB – 4 MiB | Single decode step | O(1) cursor `reset()` |
| **Layer Activation Slab** | 1 MiB – 16 MiB | Single forward pass | Ping-pong double buffer reuse |
| **KV-Cache Ring Pool** | Fixed budget (`max_kv_cache_bytes`) | Active session | Sliding window / eviction by oldest position |
| **Shard Page Cache** | Page-aligned (4 KiB / 16 KiB) | On-demand | `munmap` / `madvise(MADV_DONTNEED)` |

Align every tensor slab to `64` bytes (AVX-512 / NEON cache line) and file mappings to `4096` bytes (`16384` bytes on Android 15+ 16K-page kernels and Apple Silicon).

---

## 2. Fragmentation Prevention
1. **No mid-inference `malloc`/`free`:** Pre-size scratch arenas and activation slabs from the manifest's largest layer dimensions at model load time.
2. **Power-of-two slab buckets:** Small metadata objects reuse fixed-size slots inside slabs, keeping external fragmentation near zero.
3. **Immutable shards stay outside the heap:** Read-only weight shards live in page-backed file mappings, not heap `Vec<u8>` copies (when native OS `mmap` is enabled).

---

## 3. Shard-Page Eviction Policy
When total `.rshard` size on disk exceeds the configured `max_rss_bytes`:
- Track last-used step index per shard in `ShardRegistry`.
- Evict least-recently-used (LRU) inactive shards first:
  - Unix: `madvise(ptr, len, MADV_DONTNEED)` or `munmap`.
  - Windows: `UnmapViewOfFile` for cold segments.
- Pin embedding and active output-head shards to avoid cold page-fault stalls on every token.

---

## 4. OOM Fallback Rules
1. Reject allocation early with explicit status (`RORN_ERR_OUT_OF_MEMORY`) instead of triggering the OS OOM killer.
2. First recovery step: evict cold `.rshard` mappings and reset unused scratch arenas.
3. Second recovery step (if allowed by `ExecutionMode != StrictPrimaryOnly`): cap context window or drop optional adapter shards, logging the exact degradation to the benchmark contract.
4. Never silently report reduced-context or reduced-precision runs as baseline-equivalent.
