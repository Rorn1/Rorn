# Rorn Growable Shard Integrity & Recovery Policy (Phase 18)

Defines atomic update guarantees, corruption rollback rules, duplicate-ID protection, and schema-alignment notes for `.rshard` v1 files and `manifest.json`.

## 1. Atomic Manifest & Shard Commit Sequence

Finalized `.rshard` files are strictly immutable. Every append follows the crash-safe order defined in `ai/spec/shard_protocol.md`:

1. Write the new shard (`RSHD` 28-byte little-endian header + tensor payload + IEEE CRC-32 `0xEDB88320`) to `shard_NNNN.rshard.tmp`.
2. Call `fsync` on the temporary shard file and verify header bounds (`len >= 28`, `version == 1`, `quant_tag` in `{1, 2, 3}`, `28 + payload_len == len`, and CRC-32 match when `flags & 0x01 != 0`).
3. Atomically rename `shard_NNNN.rshard.tmp` to `shard_NNNN.rshard`.
4. Append the new `ShardEntry` in memory (`GrowableManifest::append_shard`), checking non-empty `id`/`file`, valid `quant` (`f32`, `q8_0`, `q4_0`), unique `id`, and overflow-safe `total_params += param_delta`.
5. Serialize deterministically via `GrowableManifest::to_json()` into `manifest.json.tmp`.
6. Call `fsync` on `manifest.json.tmp` and atomically rename it over `manifest.json`.

If power fails or an error occurs during steps 1–5, the previous `manifest.json` remains intact and uncorrupted.

## 2. Rollback Rules on Verification Failure

Any reader or append driver MUST reject and roll back a candidate shard whenever:

- Total length is `< 28` bytes (truncated header).
- Magic bytes are not ASCII `RSHD` (`0x52 0x53 0x48 0x44`).
- Format version is not `1`.
- `quant_tag` is not `1` (`f32`), `2` (`q8_0`), or `3` (`q4_0`).
- `28 + payload_len` overflows `usize` or exceeds file length (truncated payload).
- `flags & 0x01 != 0` and computed IEEE CRC-32 differs from `header.crc32`.

Rollback actions:
1. Do **not** update or overwrite `manifest.json`.
2. Delete the unreferenced `.tmp` file (and quarantine any unreferenced partial `.rshard` file outside the manifest).
3. Keep serving the prior committed manifest snapshot cleanly.

## 3. Duplicate Shard-ID & Total-Params Invariants

- **Unique shard IDs:** `GrowableManifest::append_shard` and `verify_shard_roundtrip.sh` both reject duplicate `id` values across `shards`.
- **Exact cumulative total:** `total_params` MUST equal the exact sum of `param_delta` across all committed entries in `shards` (checked with overflow protection).
- **Physical block alignment:** For `32`-weight blocks, payload sizes match `f32` = `128` B/block, `q8_0` = `36` B/block, and `q4_0` = `18` B/block after the `28`-byte header.

## 4. Known Runtime vs Phase 0 Schema Alignment Note

`ai/growable_graph/src/manifest.rs` (`GrowableManifest`) and `tests/shard_roundtrip/sample_manifest.json` serialize the compact runtime shape:

- Top-level: `model_name`, `total_params`, `shards`
- Per-shard: `id`, `file`, `param_delta`, `quant`, `bytes`

The earlier Phase 0 draft schema (`schemas/shard-manifest.schema.json`) uses stricter snapshot names (`model_id`, `schema_version`, `sequence`, `alignment_bytes`, `quantization`, and per-shard `path`, `role`, `byte_len`, `param_count`, `dtype`, `sha256` with `additionalProperties: false`). Do not silently mix keys between the two formats; align them under a dedicated versioned migration (`schema_version = 2` or updated v1 contract) before changing `GrowableManifest::to_json()`.
