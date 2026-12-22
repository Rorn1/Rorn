/**
 * Minimal zero-dependency ES module wrapper for the Rorn Wasm C-ABI bridge.
 *
 * Expects the Wasm module to export:
 *   - memory (WebAssembly.Memory)
 *   - rorn_abi_version() -> u32
 *   - rorn_check_src(ptr, len) -> i32
 *   - rorn_compile_to_rir(ptr, len, strip_debug, out_buf_ptr) -> i32
 *   - rorn_emit_c(ptr, len, out_buf_ptr) -> i32
 *   - rorn_free_buf(ptr, len, cap)
 *
 * Callers provide a `scratchOffset` (default 1024) in linear memory for short-lived
 * input strings and the 12-byte wasm32 RornBuf out-slot, or pass custom `alloc`/`free`.
 */

export const RORN_ABI_VERSION = 1;

export const RornStatus = Object.freeze({
  OK: 0,
  ERR_NULL: 1,
  ERR_LEX: 2,
  ERR_PARSE: 3,
  ERR_IO: 4,
  ERR_INTERNAL: 5,
});

const STATUS_NAMES = Object.freeze({
  0: "RORN_OK",
  1: "RORN_ERR_NULL",
  2: "RORN_ERR_LEX",
  3: "RORN_ERR_PARSE",
  4: "RORN_ERR_IO",
  5: "RORN_ERR_INTERNAL",
});

export class RornBridgeError extends Error {
  constructor(status, operation) {
    const label = STATUS_NAMES[status] ?? `UNKNOWN(${status})`;
    super(`${operation} failed with ${label} (code=${status})`);
    this.name = "RornBridgeError";
    this.status = status;
  }
}

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });

function alignUp(value, align) {
  return (value + (align - 1)) & ~(align - 1);
}

/**
 * Wraps an already instantiated WebAssembly.Instance exposing Rorn C-ABI exports.
 */
export function createRornBridge(instance, options = {}) {
  const exports = instance.exports;
  const memory = exports.memory;
  if (!memory) {
    throw new Error("Wasm instance must export 'memory'.");
  }

  const version = exports.rorn_abi_version();
  if (version !== RORN_ABI_VERSION) {
    throw new Error(`Rorn ABI mismatch: expected ${RORN_ABI_VERSION}, got ${version}`);
  }

  const scratchBase = alignUp(options.scratchOffset ?? 1024, 8);
  const customAlloc = typeof options.alloc === "function" ? options.alloc : null;
  const customFree = typeof options.free === "function" ? options.free : null;

  function ensureCapacity(requiredEnd) {
    const current = memory.buffer.byteLength;
    if (requiredEnd <= current) {
      return;
    }
    const pageSize = 65536;
    const missingPages = Math.ceil((requiredEnd - current) / pageSize);
    memory.grow(missingPages);
  }

  function withInputAndOutBuf(src, fn) {
    const encoded = encoder.encode(src);
    const outBufSize = 12; // wasm32: ptr (u32), len (u32), cap (u32)

    if (customAlloc && customFree) {
      const outPtr = customAlloc(outBufSize, 4);
      const srcPtr = encoded.length > 0 ? customAlloc(encoded.length, 1) : outPtr;
      try {
        if (encoded.length > 0) {
          new Uint8Array(memory.buffer, srcPtr, encoded.length).set(encoded);
        }
        new DataView(memory.buffer, outPtr, outBufSize).setUint32(0, 0, true);
        new DataView(memory.buffer, outPtr, outBufSize).setUint32(4, 0, true);
        new DataView(memory.buffer, outPtr, outBufSize).setUint32(8, 0, true);
        return fn(srcPtr, encoded.length, outPtr);
      } finally {
        if (encoded.length > 0) {
          customFree(srcPtr, encoded.length, 1);
        }
        customFree(outPtr, outBufSize, 4);
      }
    }

    const outPtr = scratchBase;
    const srcPtr = alignUp(outPtr + outBufSize, 8);
    ensureCapacity(srcPtr + encoded.length);
    new DataView(memory.buffer, outPtr, outBufSize).setUint32(0, 0, true);
    new DataView(memory.buffer, outPtr, outBufSize).setUint32(4, 0, true);
    new DataView(memory.buffer, outPtr, outBufSize).setUint32(8, 0, true);
    if (encoded.length > 0) {
      new Uint8Array(memory.buffer, srcPtr, encoded.length).set(encoded);
    }
    return fn(srcPtr, encoded.length, outPtr);
  }

  function readAndFreeOutBuf(outPtr) {
    // Re-read memory.buffer after any Wasm call to avoid detached views.
    const view = new DataView(memory.buffer, outPtr, 12);
    const ptr = view.getUint32(0, true);
    const len = view.getUint32(4, true);
    const cap = view.getUint32(8, true);
    try {
      if (ptr === 0 || len === 0) {
        return new Uint8Array(0);
      }
      return new Uint8Array(memory.buffer, ptr, len).slice();
    } finally {
      if (ptr !== 0 && cap > 0) {
        exports.rorn_free_buf(ptr, len, cap);
      }
    }
  }

  return {
    abiVersion() {
      return exports.rorn_abi_version();
    },

    checkSrc(src) {
      return withInputAndOutBuf(src, (srcPtr, srcLen) =>
        exports.rorn_check_src(srcPtr, srcLen)
      );
    },

    compileToRir(src, stripDebug = false) {
      return withInputAndOutBuf(src, (srcPtr, srcLen, outPtr) => {
        const status = exports.rorn_compile_to_rir(
          srcPtr,
          srcLen,
          stripDebug ? 1 : 0,
          outPtr
        );
        const bytes = readAndFreeOutBuf(outPtr);
        if (status !== RornStatus.OK) {
          throw new RornBridgeError(status, "rorn_compile_to_rir");
        }
        return bytes;
      });
    },

    emitC(src) {
      return withInputAndOutBuf(src, (srcPtr, srcLen, outPtr) => {
        const status = exports.rorn_emit_c(srcPtr, srcLen, outPtr);
        const bytes = readAndFreeOutBuf(outPtr);
        if (status !== RornStatus.OK) {
          throw new RornBridgeError(status, "rorn_emit_c");
        }
        return decoder.decode(bytes);
      });
    },
  };
}
