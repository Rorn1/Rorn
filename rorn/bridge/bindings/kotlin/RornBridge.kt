package dev.rorn.bridge

/**
 * Android-ready Kotlin JNI wrapper for the Rorn C-ABI v1 bridge.
 *
 * Supported Android ABIs (place compiled librorn_bridge.so + JNI shim in jniLibs/<abi>/):
 *   - arm64-v8a    (aarch64-linux-android)
 *   - armeabi-v7a  (armv7-linux-androideabi)
 *   - x86          (i686-linux-android)
 *   - x86_64       (x86_64-linux-android)
 */
class RornBridge {
    companion object {
        const val ABI_VERSION: Int = 1

        const val STATUS_OK: Int = 0
        const val STATUS_ERR_NULL: Int = 1
        const val STATUS_ERR_LEX: Int = 2
        const val STATUS_ERR_PARSE: Int = 3
        const val STATUS_ERR_IO: Int = 4
        const val STATUS_ERR_INTERNAL: Int = 5

        val SUPPORTED_ANDROID_ABIS: List<String> = listOf(
            "arm64-v8a",
            "armeabi-v7a",
            "x86",
            "x86_64"
        )

        init {
            System.loadLibrary("rorn_bridge_jni")
        }

        fun statusName(code: Int): String = when (code) {
            STATUS_OK -> "RORN_OK"
            STATUS_ERR_NULL -> "RORN_ERR_NULL"
            STATUS_ERR_LEX -> "RORN_ERR_LEX"
            STATUS_ERR_PARSE -> "RORN_ERR_PARSE"
            STATUS_ERR_IO -> "RORN_ERR_IO"
            STATUS_ERR_INTERNAL -> "RORN_ERR_INTERNAL"
            else -> "UNKNOWN($code)"
        }
    }

    init {
        val actualVersion = abiVersion()
        check(actualVersion == ABI_VERSION) {
            "Rorn ABI version mismatch: expected $ABI_VERSION, got $actualVersion"
        }
    }

    external fun abiVersion(): Int

    external fun checkSrc(src: String): Int

    external fun compileToRir(src: String, stripDebug: Boolean): ByteArray

    external fun emitC(src: String): String

    fun requireValid(src: String) {
        val status = checkSrc(src)
        if (status != STATUS_OK) {
            throw IllegalArgumentException(
                "Rorn syntax check failed with ${statusName(status)} (code=$status)"
            )
        }
    }
}
