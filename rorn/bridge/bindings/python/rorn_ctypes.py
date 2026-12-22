"""Stdlib-only Python ctypes wrapper for the Rorn C-ABI bridge (librorn_bridge)."""

from __future__ import annotations

import ctypes
import os
import platform
from pathlib import Path
from typing import Optional

RORN_ABI_VERSION = 1

RORN_OK = 0
RORN_ERR_NULL = 1
RORN_ERR_LEX = 2
RORN_ERR_PARSE = 3
RORN_ERR_IO = 4
RORN_ERR_INTERNAL = 5

_STATUS_NAMES = {
    RORN_OK: "RORN_OK",
    RORN_ERR_NULL: "RORN_ERR_NULL",
    RORN_ERR_LEX: "RORN_ERR_LEX",
    RORN_ERR_PARSE: "RORN_ERR_PARSE",
    RORN_ERR_IO: "RORN_ERR_IO",
    RORN_ERR_INTERNAL: "RORN_ERR_INTERNAL",
}


class RornBuf(ctypes.Structure):
    _fields_ = [
        ("ptr", ctypes.POINTER(ctypes.c_uint8)),
        ("len", ctypes.c_size_t),
        ("cap", ctypes.c_size_t),
    ]


class RornError(RuntimeError):
    """Raised when a Rorn C-ABI call returns a non-zero RornStatus."""

    def __init__(self, status: int, operation: str) -> None:
        self.status = status
        name = _STATUS_NAMES.get(status, f"UNKNOWN({status})")
        super().__init__(f"{operation} failed with {name} (code={status})")


def _default_library_name() -> str:
    system = platform.system()
    if system == "Windows":
        return "rorn_bridge.dll"
    if system == "Darwin":
        return "librorn_bridge.dylib"
    return "librorn_bridge.so"


def _find_library(explicit_path: Optional[os.PathLike[str] | str]) -> Path:
    if explicit_path is not None:
        return Path(explicit_path)

    env_path = os.environ.get("RORN_BRIDGE_LIB")
    if env_path:
        return Path(env_path)

    lib_name = _default_library_name()
    repo_root = Path(__file__).resolve().parents[3]
    candidates = [
        repo_root / "target" / "release" / lib_name,
        repo_root / "target" / "debug" / lib_name,
        Path.cwd() / lib_name,
    ]
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    raise FileNotFoundError(
        f"Could not locate {lib_name}. Build rorn_bridge first or pass lib_path."
    )


class RornBridge:
    """Thread-safe wrapper around the stateless Rorn C-ABI v1 library."""

    def __init__(self, lib_path: Optional[os.PathLike[str] | str] = None) -> None:
        resolved = _find_library(lib_path)
        self._lib = ctypes.CDLL(str(resolved))

        self._lib.rorn_abi_version.argtypes = []
        self._lib.rorn_abi_version.restype = ctypes.c_uint32

        self._lib.rorn_check_src.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
        self._lib.rorn_check_src.restype = ctypes.c_int32

        self._lib.rorn_compile_to_rir.argtypes = [
            ctypes.c_char_p,
            ctypes.c_size_t,
            ctypes.c_uint8,
            ctypes.POINTER(RornBuf),
        ]
        self._lib.rorn_compile_to_rir.restype = ctypes.c_int32

        self._lib.rorn_emit_c.argtypes = [
            ctypes.c_char_p,
            ctypes.c_size_t,
            ctypes.POINTER(RornBuf),
        ]
        self._lib.rorn_emit_c.restype = ctypes.c_int32

        self._lib.rorn_free_buf.argtypes = [RornBuf]
        self._lib.rorn_free_buf.restype = None

        version = int(self._lib.rorn_abi_version())
        if version != RORN_ABI_VERSION:
            raise RuntimeError(
                f"Rorn ABI version mismatch: expected {RORN_ABI_VERSION}, got {version}"
            )

    def abi_version(self) -> int:
        return int(self._lib.rorn_abi_version())

    def check_src(self, src: str) -> int:
        encoded = src.encode("utf-8")
        return int(self._lib.rorn_check_src(encoded, len(encoded)))

    def compile_to_rir(self, src: str, strip_debug: bool = False) -> bytes:
        encoded = src.encode("utf-8")
        out = RornBuf()
        try:
            status = int(
                self._lib.rorn_compile_to_rir(
                    encoded,
                    len(encoded),
                    1 if strip_debug else 0,
                    ctypes.byref(out),
                )
            )
            if status != RORN_OK:
                raise RornError(status, "rorn_compile_to_rir")
            if not out.ptr or out.len == 0:
                return b""
            return ctypes.string_at(out.ptr, out.len)
        finally:
            self._lib.rorn_free_buf(out)

    def emit_c(self, src: str) -> str:
        encoded = src.encode("utf-8")
        out = RornBuf()
        try:
            status = int(
                self._lib.rorn_emit_c(
                    encoded,
                    len(encoded),
                    ctypes.byref(out),
                )
            )
            if status != RORN_OK:
                raise RornError(status, "rorn_emit_c")
            if not out.ptr or out.len == 0:
                return ""
            return ctypes.string_at(out.ptr, out.len).decode("utf-8")
        finally:
            self._lib.rorn_free_buf(out)
