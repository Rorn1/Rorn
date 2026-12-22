#ifndef RORN_ABI_H
#define RORN_ABI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define RORN_ABI_VERSION 1u

typedef enum RornStatus {
    RORN_OK = 0,
    RORN_ERR_NULL = 1,
    RORN_ERR_LEX = 2,
    RORN_ERR_PARSE = 3,
    RORN_ERR_IO = 4,
    RORN_ERR_INTERNAL = 5
} RornStatus;

typedef struct RornBuf {
    uint8_t* ptr;
    size_t len;
    size_t cap;
} RornBuf;

uint32_t rorn_abi_version(void);

RornStatus rorn_check_src(const char* src, size_t len);

RornStatus rorn_compile_to_rir(
    const char* src,
    size_t len,
    uint8_t strip_debug,
    RornBuf* out_buf
);

RornStatus rorn_emit_c(
    const char* src,
    size_t len,
    RornBuf* out_buf
);

void rorn_free_buf(RornBuf buf);

#ifdef __cplusplus
}
#endif

#endif /* RORN_ABI_H */
