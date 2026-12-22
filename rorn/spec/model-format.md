# Rorn Growable AI Model & Shard Format (`.rshard`)

- **Freeze Version:** `v0.1.0-freeze`
- **Manifest File:** `manifest.json` (validated by `schemas/shard-manifest.schema.json`)
- **Shard Extension:** `.rshard`
- **Shard Magic:** `RSHD` (`0x52 0x53 0x48 0x44`)
- **Format Version:** `1`

---

## 1. Architecture Overview

Rorn models do **not** lock parameter count into a single static archive. A model directory consists of:

```text
my-model/
├── manifest.json          # Active immutable manifest snapshot
├── manifest.v1.json       # Optional prior snapshot for rollback
├── base-0000.rshard       # Append-only immutable weight shard (seq 0)
├── growth-0001.rshard     # Appended layers / experts / adapters (seq 1)
└── growth-0002.rshard     # Further expansion (seq 2)
```

- **Immutability:** Once finalized and hashed, a `.rshard` file is never modified in place.
- **Growth by Append:** Adding capacity writes a new `.rshard` with incremented `sequence`, updates a new `manifest.json` containing the prior manifest SHA-256 (`parent_manifest_sha256`), and swaps the manifest atomically (`fsync` + `rename`).
- **Rollback Safety:** Prior manifests remain valid because base shards are never mutated.

---

## 2. Binary Layout of a `.rshard` File

```text
+--------------------------------------------------+
| Fixed Header (16 bytes)                          |
+--------------------------------------------------+
| Varint Metadata Table (LEB128)                   |
+--------------------------------------------------+
| Zero Padding to `data_alignment` boundary        |
+--------------------------------------------------+
| Tensor Payload Region (mmap-aligned raw bytes)   |
+--------------------------------------------------+
| Optional Footer SHA-256 (32 bytes, if flagged)   |
+--------------------------------------------------+
```

### Fixed Header (16 bytes, little-endian)

| Offset | Size | Field | Description |
|--------|------|-------|-------------|
| 0 | 4 | `magic` | ASCII `RSHD` (`0x52 0x53 0x48 0x44`) |
| 4 | 2 | `version` | `u16` format version (`1`) |
| 6 | 2 | `flags` | `u16` bitfield: bit `0` = footer SHA-256 present, bit `1` = read-only mmap hint |
| 8 | 4 | `alignment_bytes` | `u32` payload alignment power of two (minimum `64`, default `4096`) |
| 12 | 4 | `tensor_count` | `u32` number of tensor descriptors in metadata table |

### Varint Metadata Table (LEB128)

Immediately following the 16-byte header, `tensor_count` descriptors are serialized sequentially using unsigned LEB128 varints:

1. `name_len: varint` + UTF-8 tensor name bytes (e.g., `"layers.12.attn.q.weight"`).
2. `role: u8` (`0x01` = dense weight, `0x02` = bias, `0x03` = LoRA/adapter, `0x04` = router/gate, `0x05` = embedding, `0x06` = norm).
3. `dtype: u8` quantization / element code (table below).
4. `rank: varint` + `rank` dimensions (`dim[i]: varint`).
5. `data_offset: varint` — byte offset relative to start of the **Tensor Payload Region** (MUST be a multiple of the tensor's alignment requirement).
6. `byte_len: varint` — exact packed payload length in bytes.
7. `group_size: varint` — quantization block/group size (`0` for unquantized types, e.g., `32`, `64`, `128` for block-quantized types).

After the final descriptor, zero bytes are inserted until the file offset is a multiple of `alignment_bytes`.

---

## 3. Quantization & Element Metadata (`dtype`)

| Code | Name | Bits / Weight (approx.) | Notes |
|------|------|-------------------------|-------|
| `0x01` | `f32` | 32.0 | IEEE-754 float32 |
| `0x02` | `f16` | 16.0 | IEEE-754 float16 |
| `0x03` | `bf16` | 16.0 | BFloat16 |
| `0x04` | `int8` | 8.0 | Symmetric/per-group int8 + scale |
| `0x05` | `q8_0` | 8.5 | Block-quantized 8-bit (`group_size` = 32) |
| `0x06` | `q4_0` | 4.5 | Block-quantized 4-bit (`group_size` = 32) |
| `0x07` | `q4_k` | 4.5–4.9 | Super-block mixed 4-bit quantization |
| `0x08` | `q2_k` | 2.6 | Extreme low-memory 2-bit super-block |
| `0x09` | `nf4` | 4.25 | NormalFloat 4-bit quantization |

Scale and zero-point arrays for quantized tensors are stored inline inside each block or as paired tensors referenced by `<name>.scale`.

---

## 4. `mmap` Alignment & Memory Safety Rules

1. **Page Alignment:** The Tensor Payload Region MUST start at a multiple of `alignment_bytes` (default `4096` bytes to satisfy Linux/macOS/Android 4 KiB pages). For 16 KiB-page targets (e.g., Apple Silicon, Android 15+ 16K kernels), writers SHOULD use `alignment_bytes = 16384`.
2. **SIMD Alignment:** Every individual tensor `data_offset` within the payload region MUST be a multiple of `64` bytes (AVX-512 / NEON cache-line alignment).
3. **Bounds Validation:** Before dereferencing any mapped tensor pointer, loaders MUST verify:
   - `header_end <= payload_start <= file_size`
   - `data_offset + byte_len <= file_size - payload_start` (checked arithmetic, no integer overflow)
   - `byte_len` matches the packed size derived from `dims`, `dtype`, and `group_size`.
4. **Read-Only Mapping:** Inference loaders MUST map shards with `PROT_READ` / `MAP_PRIVATE` (or OS equivalent) and never write back to immutable `.rshard` pages.
5. **RAM & KV-Cache Guardrail:** Total disk size of appended shards MAY exceed physical RAM. Runtimes MUST enforce a configurable `max_rss_bytes` budget (unmapping cold shards via `munmap`/`madvise(MADV_DONTNEED)`) and an explicit `max_kv_cache_bytes` limit.
