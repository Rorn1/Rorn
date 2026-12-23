# Rorn Appendable Shard Protocol (`.rshard`)

- **Protocol Version:** `1`
- **Magic Header:** `RSHD` (`0x52 0x53 0x48 0x44`)
- **Manifest File:** `manifest.json`
- **Design Goal:** Models have **no pre-locked static parameter count**. Training appends immutable `.rshard` segments and atomically updates `manifest.json` instead of rewriting prior checkpoints.

---

## 1. Binary Shard Header (28 bytes, little-endian)

| Offset | Size | Field | Description |
|--------|------|-------|-------------|
| 0 | 4 | `magic` | ASCII `RSHD` (`0x52 0x53 0x48 0x44`) |
| 4 | 2 | `version` | `u16` format version (`1`) |
| 6 | 1 | `quant_tag` | `1` = `f32`, `2` = `q8_0`, `3` = `q4_0` |
| 7 | 1 | `flags` | Bit `0` (`0x01`) = IEEE CRC-32 checksum over payload is active |
| 8 | 8 | `param_delta` | `u64` number of parameters introduced by this shard |
| 16 | 8 | `payload_len` | `u64` exact byte length of the tensor payload immediately following the header |
| 24 | 4 | `crc32` | `u32` IEEE CRC-32 (polynomial `0xEDB88320`) of payload bytes `[28 .. 28 + payload_len]` |

Loaders MUST reject any shard where:
- Total length `< 28` bytes
- `magic != [0x52, 0x53, 0x48, 0x44]`
- `version != 1`
- `quant_tag` is not in `{1, 2, 3}`
- `28 + payload_len` overflows `usize` or exceeds file length
- `28 + payload_len` does not equal the complete file length (trailing bytes are rejected)
- `flags & 0x01 != 0` and computed CRC-32 differs from `header.crc32`

---

## 2. Quantization Tags

| Tag | Name | Block Layout | Bytes / 32 Weights |
|-----|------|--------------|--------------------|
| `1` | `f32` | Raw IEEE-754 float32 | 128 bytes |
| `2` | `q8_0` | `f32` scale (4 B) + 32 × `i8` (32 B) | 36 bytes (~71.9% smaller) |
| `3` | `q4_0` | `f16` scale (2 B) + 32 × 4-bit nibbles (16 B) | 18 bytes (~85.9% smaller) |

---

## 3. Append-Only Training & Atomic Manifest Update

Training steps never overwrite finalized shards:

```text
model_dir/
├── manifest.json         # Updated atomically via write-temp + fsync + rename
├── shard_0001.rshard     # Base parameters (immutable once written)
├── shard_0002.rshard     # Appended block / adapter / expert delta
└── shard_0003.rshard     # Continued growth delta
```

Atomic commit sequence:
1. Write new shard bytes to `shard_NNNN.rshard.tmp` (with header + CRC-32).
2. `fsync` the shard file and atomically rename to `shard_NNNN.rshard`.
3. Append the `ShardEntry` to `GrowableManifest` (`total_params += param_delta`).
4. Serialize deterministically via `GrowableManifest::to_json()`.
5. Write `manifest.json.tmp`, `fsync`, and atomically rename over `manifest.json`.

If power fails during steps 1–4, the previous `manifest.json` remains intact and uncorrupted.

---

## 4. Paging, Alignment & Hardware Bounds

- Removing the static parameter ceiling enables incremental disk growth; physical RAM remains bounded only via quantized weights, selective active shard loading (`ShardRegistry`), and read-only paged loading (`mmap_loader`).
- `mmap_loader` validates headers and bounds before returning payload slices, using platform-guarded hooks (`#[cfg(unix)]`, `#[cfg(windows)]`) and a safe zero-`unsafe` read-only buffered fallback.
