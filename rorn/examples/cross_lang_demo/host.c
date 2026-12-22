#include <stdio.h>
#include <string.h>
#include "rorn_abi.h"

int main(void) {
    const char* sample =
        "f main() {\n"
        "  v msg = \"Hello Rorn\";\n"
        "  print(msg);\n"
        "  r 0;\n"
        "}\n";
    size_t src_len = strlen(sample);

    uint32_t abi = rorn_abi_version();
    printf("Rorn C-ABI version: %u\n", abi);
    if (abi != RORN_ABI_VERSION) {
        fprintf(stderr, "ERROR: expected ABI version %u, got %u\n", RORN_ABI_VERSION, abi);
        return 1;
    }

    RornStatus check_status = rorn_check_src(sample, src_len);
    if (check_status != RORN_OK) {
        fprintf(stderr, "ERROR: rorn_check_src failed with status %d\n", (int)check_status);
        return 1;
    }

    RornBuf rir = { NULL, 0, 0 };
    RornStatus build_status = rorn_compile_to_rir(sample, src_len, 0, &rir);
    if (build_status != RORN_OK) {
        fprintf(stderr, "ERROR: rorn_compile_to_rir failed with status %d\n", (int)build_status);
        rorn_free_buf(rir);
        return 1;
    }

    if (rir.len < 8 || rir.ptr == NULL ||
        rir.ptr[0] != 0x52 || rir.ptr[1] != 0x4F ||
        rir.ptr[2] != 0x52 || rir.ptr[3] != 0x49) {
        fprintf(stderr, "ERROR: invalid .rir header magic\n");
        rorn_free_buf(rir);
        return 1;
    }

    printf("Verified RORI magic header.\n");
    printf("Size comparison: .ror = %zu bytes | .rir = %zu bytes\n", src_len, rir.len);

    rorn_free_buf(rir);
    rir.ptr = NULL;
    rir.len = 0;
    rir.cap = 0;

    return 0;
}
