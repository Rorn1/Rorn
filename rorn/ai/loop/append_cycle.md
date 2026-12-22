# Rorn Continuous Growable AI Loop (`ai/loop/`)

This document defines the safe, local-first append-only training loop for Rorn models using `.rshard` segments and atomic `manifest.json` updates (`ai/spec/shard_protocol.md`).

## Append-Only Cycle

```text
snapshot manifest -> train delta -> write shard.tmp -> verify RSHD + CRC-32 -> fsync & rename shard -> atomic manifest.json update -> eval/drift gate
```

1. **Snapshot manifest:** Read and copy the current `manifest.json` into a rollback buffer (`manifest.prev.json` in a temp or snapshot directory). Record the existing `total_params` and shard count.
2. **Train new delta locally:** Run one bounded training/expansion step producing new parameters (`param_delta`) quantized as `f32` (`tag 1`), `q8_0` (`tag 2`, 36 bytes / 32 weights), or `q4_0` (`tag 3`, 18 bytes / 32 weights). Never modify previously finalized `shard_NNNN.rshard` files.
3. **Stage new shard:** Serialize the 28-byte little-endian `RSHD` header (`magic = RSHD`, `version = 1`, `quant_tag`, `flags = 0x01` enabling IEEE CRC-32 polynomial `0xEDB88320`, `param_delta`, `payload_len`, `crc32`) followed by payload bytes into `shard_NNNN.rshard.tmp`.
4. **Verify before commit:**
   - Reject if file size `< 28` bytes or `28 + payload_len` overflows or differs from file length.
   - Reject if `magic != "RSHD"`, `version != 1`, or `quant_tag` not in `{1, 2, 3}`.
   - Recompute IEEE CRC-32 over `[28 .. 28 + payload_len]` and verify equality with `header.crc32`.
   - Reject duplicate shard IDs or `total_params + param_delta` overflow.
5. **Commit shard atomically:** `fsync` `shard_NNNN.rshard.tmp` and atomically rename to `shard_NNNN.rshard`.
6. **Commit manifest atomically:** Append the new `ShardEntry` to `GrowableManifest`, serialize deterministically via `to_json()`, write `manifest.json.tmp`, `fsync`, and atomically rename over `manifest.json`.
7. **Drift & regression gate:** Evaluate the updated checkpoint against a fixed local holdout set and compare loss/perplexity, peak RSS, and active shard count against the snapshot baseline.

## Abort & Rollback Rules

- **Crash before step 6:** `manifest.json` still references only previously finalized shards; delete any leftover `*.tmp` or unreferenced `shard_NNNN.rshard` before retrying.
- **Checksum or header failure:** Abort immediately before modifying `manifest.json`. Remove only the invalid `.tmp` file and log a structured diagnostic (`source: "ai_shard"`).
- **Training drift / catastrophic forgetting:** If holdout metrics degrade past the configured threshold, restore `manifest.prev.json` atomically so inference rolls back to the prior checkpoint without destroying diagnostic logs or prior immutable shards.
- **Mixed quantization safety:** Keep quantization tags explicit per shard; never silently reinterpret a `q8_0` or `q4_0` shard as `f32`.
- **RAM bound invariant:** Unbounded disk growth is valid; active resident memory MUST stay bounded by paged read-only loading (`mmap_loader`) and selective shard activation (`ShardRegistry`).
