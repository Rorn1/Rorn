import Foundation

@frozen
public enum RornStatus: Int32, Equatable {
    public static let RORN_OK: Int32 = 0
    public static let RORN_ERR_RIR_TRUNCATED: Int32 = 1
    public static let RORN_ERR_SHARD_CRC: Int32 = 2
    public static let RORN_ERR_MEM_BUDGET: Int32 = 3
    public static let RORN_FALLBACK_NATIVE_BRIDGE: Int32 = 4

    case ok = 0
    case errRirTruncated = 1
    case errShardCrc = 2
    case errMemBudget = 3
    case fallbackNativeBridge = 4
}

@_silgen_name("rorn_abi_version")
private func cRornAbiVersion() -> UInt32

@_silgen_name("rorn_rir_verify")
private func cRornVerifyRir(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> Int32

@_silgen_name("rorn_shard_append_check")
private func cRornCheckShardAppend(
    _ ptr: UnsafePointer<UInt8>?,
    _ len: Int,
    _ maxBudgetBytes: Int
) -> Int32

@_silgen_name("rorn_free_buffer")
private func cRornFreeBuffer(_ ptr: UnsafeMutablePointer<UInt8>?, _ len: Int)

public enum RornBridge {
    public static func abiVersion() -> UInt32 {
        cRornAbiVersion()
    }

    public static func verifyRir(_ data: Data) -> RornStatus {
        let result: Int32 = data.withUnsafeBytes { rawBuffer in
            if let ptr = rawBuffer.bindMemory(to: UInt8.self).baseAddress {
                return cRornVerifyRir(ptr, data.count)
            }
            return cRornVerifyRir(nil, data.count)
        }
        return RornStatus(rawValue: result) ?? .fallbackNativeBridge
    }

    public static func checkShardAppend(
        _ data: Data,
        maxBudgetBytes: Int
    ) -> RornStatus {
        guard maxBudgetBytes >= 0 else {
            return .errMemBudget
        }
        let result: Int32 = data.withUnsafeBytes { rawBuffer in
            if let ptr = rawBuffer.bindMemory(to: UInt8.self).baseAddress {
                return cRornCheckShardAppend(ptr, data.count, maxBudgetBytes)
            }
            return cRornCheckShardAppend(nil, data.count, maxBudgetBytes)
        }
        return RornStatus(rawValue: result) ?? .fallbackNativeBridge
    }

    public static func freeBuffer(_ ptr: UnsafeMutablePointer<UInt8>?, length: Int) {
        cRornFreeBuffer(ptr, length)
    }
}
