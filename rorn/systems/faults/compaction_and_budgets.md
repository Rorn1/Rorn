# Rorn Shard Compaction and Memory-Budget Fault Contract

## Offline shard compaction

Compaction begins only after all candidate `.rshard` increments pass header,
version, bounds, payload-length, quant-tag, and IEEE CRC-32 verification.
Verified increments may be merged into a new compacted delta only when the
`compact_threshold` is met. A compaction must not rewrite, truncate, or mutate
base weights or any shard already declared immutable.

The compaction sequence is:

1. Snapshot the prior immutable manifest and shard set.
2. Detect a threshold breach without allocating unbounded temporary memory.
3. Build the compacted delta from verified increments in deterministic shard-ID
   and append order.
4. Write the temporary shard, verify its payload CRC-32, fsync it, and atomically
   rename it into the shard directory.
5. Write the updated manifest to a temporary file, fsync it, and atomically
   rename it.
6. Preserve the old manifest and immutable shards if any step fails.

On out-of-space, CRC mismatch, interrupted rename, invalid increment, or
manifest inconsistency, return `ERR_SHARD_CRC` only for CRC mismatch and reject
the operation without publishing a partial compaction. No compacted file or
manifest may replace the prior valid state.

## Deterministic RAM ceilings

Low-memory profiles declare a deterministic byte ceiling. The runtime computes
the allocation footprint before reserving buffers or loading payloads. An
request that would exceed the ceiling is rejected with `ERR_MEM_BUDGET` before
allocator growth or OOM. The total includes destination buffers, symbol tables,
instruction streams, and active shard payloads as applicable.

The ceiling must be independent of wall-clock values and must not silently
discard input or return a success-shaped partial result. Benchmarks record the
configured ceiling and measured peak only; they never infer an approved budget
from an unbounded host allocation.

## JNI fallback routing

Android JNI selects a primary implementation only by explicit ABI capability
and target support. For `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`,
`FALLBACK_NATIVE_BRIDGE` is emitted only after the primary implementation
returns an explicit primary error. Automatic fallback is forbidden on malformed
input or out-of-budget allocation because those errors must remain observable.

## Error-code parity

The C-ABI, WIT boundary, host bindings, and JNI adapter use the same integer
status mapping:

| Integer | Symbol / WIT meaning |
|---|---|
| 0 | success |
| 1 | null |
| 2 | lex |
| 3 | parse |
| 4 | I/O |
| 5 | internal |

Domain fault codes such as `ERR_RIR_TRUNCATED`, `ERR_SHARD_CRC`,
`ERR_MEM_BUDGET`, and `FALLBACK_NATIVE_BRIDGE` are transport-independent
identifiers in their respective fault contract. They must not alias a normal
C-ABI success code or be translated to success by any wrapper.
