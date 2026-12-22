package rorn.interop

object RornBridge {
    const val RORN_OK = 0
    const val RORN_ERR_RIR_TRUNCATED = 1
    const val RORN_ERR_SHARD_CRC = 2
    const val RORN_ERR_MEM_BUDGET = 3
    const val RORN_FALLBACK_NATIVE_BRIDGE = 4

    val SUPPORTED_ABIS: List<String> = listOf(
        "arm64-v8a",
        "armeabi-v7a",
        "x86",
        "x86_64",
    )

    enum class ExecutionMode {
        RUST_PRIMARY_AUTO_FALLBACK,
        RUST_ONLY,
        NATIVE_FALLBACK_FORCED,
    }

    external fun rornAbiVersionNative(): Int
    external fun rornVerifyRirNative(bytes: ByteArray): Int
    external fun rornCheckShardAppendNative(bytes: ByteArray, maxBudgetBytes: Int): Int

    fun abiVersion(): Int = rornAbiVersionNative()

    fun verifyRir(
        bytes: ByteArray,
        mode: ExecutionMode = ExecutionMode.RUST_PRIMARY_AUTO_FALLBACK,
        nativeFallback: (ByteArray) -> Int = { RORN_FALLBACK_NATIVE_BRIDGE },
    ): Int {
        if (mode == ExecutionMode.NATIVE_FALLBACK_FORCED) {
            return nativeFallback(bytes)
        }
        val primary = rornVerifyRirNative(bytes)
        return if (
            mode == ExecutionMode.RUST_PRIMARY_AUTO_FALLBACK &&
            primary != RORN_OK &&
            primary == RORN_FALLBACK_NATIVE_BRIDGE
        ) {
            nativeFallback(bytes)
        } else {
            primary
        }
    }

    fun checkShardAppend(
        bytes: ByteArray,
        maxBudgetBytes: Int,
        mode: ExecutionMode = ExecutionMode.RUST_PRIMARY_AUTO_FALLBACK,
        nativeFallback: (ByteArray, Int) -> Int =
            { _, _ -> RORN_FALLBACK_NATIVE_BRIDGE },
    ): Int {
        if (maxBudgetBytes < 0) {
            return RORN_ERR_MEM_BUDGET
        }
        if (mode == ExecutionMode.NATIVE_FALLBACK_FORCED) {
            return nativeFallback(bytes, maxBudgetBytes)
        }
        val primary = rornCheckShardAppendNative(bytes, maxBudgetBytes)
        return if (
            mode == ExecutionMode.RUST_PRIMARY_AUTO_FALLBACK &&
            primary == RORN_FALLBACK_NATIVE_BRIDGE
        ) {
            nativeFallback(bytes, maxBudgetBytes)
        } else {
            primary
        }
    }

    init {
        System.loadLibrary("rorn_ffi_bridge")
    }
}
