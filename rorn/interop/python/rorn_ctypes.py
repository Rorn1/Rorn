#!/usr/bin/env python3
import argparse
import ctypes
import os
import sys

RORN_STATUS = {
    "RORN_OK": 0,
    "RORN_ERR_RIR_TRUNCATED": 1,
    "RORN_ERR_SHARD_CRC": 2,
    "RORN_ERR_MEM_BUDGET": 3,
    "RORN_FALLBACK_NATIVE_BRIDGE": 4,
}

def load_bridge(path):
    if not path:
        raise RuntimeError("compiled shared library path is required")
    library = ctypes.CDLL(os.path.abspath(path))
    library.rorn_abi_version.argtypes = []
    library.rorn_abi_version.restype = ctypes.c_uint32
    library.rorn_rir_verify.argtypes = [ctypes.POINTER(ctypes.c_uint8), ctypes.c_size_t]
    library.rorn_rir_verify.restype = ctypes.c_int32
    library.rorn_shard_append_check.argtypes = [
        ctypes.POINTER(ctypes.c_uint8),
        ctypes.c_size_t,
        ctypes.c_size_t,
    ]
    library.rorn_shard_append_check.restype = ctypes.c_int32
    library.rorn_free_buffer.argtypes = [ctypes.POINTER(ctypes.c_uint8), ctypes.c_size_t]
    library.rorn_free_buffer.restype = None
    return library

def byte_pointer(data):
    if not data:
        return None, 0
    array = (ctypes.c_uint8 * len(data)).from_buffer_copy(data)
    return array, len(data)

def live_self_test(library):
    valid_rir = b"RORI" + (1).to_bytes(2, "little") + (0).to_bytes(2, "little")
    valid_shard_payload = b"payload"
    crc32 = 0xffffffff
    for byte in valid_shard_payload:
        crc32 ^= byte
        for _ in range(8):
            crc32 = ((crc32 >> 1) ^ 0xedb88320) if crc32 & 1 else crc32 >> 1
    crc32 ^= 0xffffffff
    valid_shard = (
        b"RSHD"
        + (1).to_bytes(2, "little")
        + bytes([1, 1])
        + (32).to_bytes(8, "little")
        + len(valid_shard_payload).to_bytes(8, "little")
        + crc32.to_bytes(4, "little")
        + valid_shard_payload
    )

    rir, rir_len = byte_pointer(valid_rir)
    if library.rorn_abi_version() != 1:
        raise RuntimeError("rorn_abi_version did not return 1")
    if library.rorn_rir_verify(rir, rir_len) != RORN_STATUS["RORN_OK"]:
        raise RuntimeError("valid RORI call returned a non-zero status")

    bad_rir = b"BAD!" + valid_rir[4:]
    bad, bad_len = byte_pointer(bad_rir)
    if library.rorn_rir_verify(bad, bad_len) != RORN_STATUS["RORN_ERR_RIR_TRUNCATED"]:
        raise RuntimeError("bad RORI call did not return ERR_RIR_TRUNCATED")

    shard, shard_len = byte_pointer(valid_shard)
    if library.rorn_shard_append_check(shard, shard_len, 1024) != RORN_STATUS["RORN_OK"]:
        raise RuntimeError("valid RSHD call returned a non-zero status")
    if library.rorn_shard_append_check(shard, shard_len, 20) != RORN_STATUS["RORN_ERR_MEM_BUDGET"]:
        raise RuntimeError("RSHD budget call did not return ERR_MEM_BUDGET")

    corrupt = bytearray(valid_shard)
    corrupt[28] ^= 1
    corrupt_ptr, corrupt_len = byte_pointer(bytes(corrupt))
    if library.rorn_shard_append_check(corrupt_ptr, corrupt_len, 1024) != RORN_STATUS["RORN_ERR_SHARD_CRC"]:
        raise RuntimeError("corrupt RSHD call did not return ERR_SHARD_CRC")

def main():
    parser = argparse.ArgumentParser(description="Rorn offline ctypes bridge")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--lib", dest="library_path")
    args = parser.parse_args()

    if not args.self_test:
        parser.print_help()
        return 0

    if args.library_path:
        live_self_test(load_bridge(args.library_path))
    else:
        expected = (0, 1, 2, 3, 4)
        actual = tuple(RORN_STATUS.values())
        if tuple(actual) != expected:
            raise RuntimeError("RORN_STATUS constants are not 0..4")

    print("Rorn ctypes self-test passed")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
