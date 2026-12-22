#ifndef RORN_ABI_H
#define RORN_ABI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Rorn Phase 23 fault/runtime ABI.
 *
 * Status values are fixed integer contracts for C-ABI, WIT, JNI, and host
 * bindings. JNI implementations use native fallback only after an explicit
 * primary implementation error; malformed input and memory-budget rejection
 * must remain observable and must never trigger hidden fallback success.
 *
 * RornBuf ownership: the producing call owns and initializes ptr/len/cap.
 * Buffers passed to rorn_free_buffer() must be bridge-owned allocations whose
 * allocation capacity equals len. Call rorn_free_buffer() exactly once after
 * the consumer is finished; do not read or resize the buffer after release.
 */
#define RORN_ABI_VERSION 1u

typedef enum RornStatus {
    RORN_OK = 0,
    RORN_ERR_RIR_TRUNCATED = 1,
    RORN_ERR_SHARD_CRC = 2,
    RORN_ERR_MEM_BUDGET = 3,
    RORN_FALLBACK_NATIVE_BRIDGE = 4
} RornStatus;

typedef struct RornBuf {
    uint8_t* ptr;
    size_t len;
    size_t cap;
} RornBuf;

uint32_t rorn_abi_version(void);
RornStatus rorn_rir_verify(const uint8_t* bytes, size_t len);
RornStatus rorn_shard_append_check(
    const uint8_t* bytes,
    size_t len,
    size_t max_budget_bytes
);
void rorn_free_buffer(uint8_t* ptr, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* RORN_ABI_H */
