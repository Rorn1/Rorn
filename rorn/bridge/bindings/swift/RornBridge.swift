import Foundation

/// Swift wrapper around the Rorn C-ABI v1 header (`rorn_abi.h`).
/// Import `rorn_abi.h` via your bridging header or Swift modulemap before compiling.
public enum RornBridgeError: Error, CustomStringConvertible {
    case abiMismatch(expected: UInt32, actual: UInt32)
    case status(code: Int32, operation: String)
    case invalidUtf8Output

    public var description: String {
        switch self {
        case let .abiMismatch(expected, actual):
            return "Rorn ABI mismatch: expected \(expected), got \(actual)"
        case let .status(code, operation):
            return "\(operation) failed with RornStatus(\(code))"
        case .invalidUtf8Output:
            return "Rorn emitted invalid UTF-8 output"
        }
    }
}

public enum RornBridge {
    public static let expectedAbiVersion: UInt32 = 1

    public static func abiVersion() -> UInt32 {
        return rorn_abi_version()
    }

    public static func verifyAbiVersion() throws {
        let actual = rorn_abi_version()
        guard actual == expectedAbiVersion else {
            throw RornBridgeError.abiMismatch(expected: expectedAbiVersion, actual: actual)
        }
    }

    public static func checkSrc(_ src: String) -> Int32 {
        let bytes = Array(src.utf8)
        let status = bytes.withUnsafeBytes { raw -> RornStatus in
            let ptr = raw.baseAddress?.assumingMemoryBound(to: CChar.self)
            return rorn_check_src(ptr, bytes.count)
        }
        return Int32(status.rawValue)
    }

    public static func compileToRir(_ src: String, stripDebug: Bool = false) throws -> Data {
        try verifyAbiVersion()
        let bytes = Array(src.utf8)
        var outBuf = RornBuf(ptr: nil, len: 0, cap: 0)
        defer { rorn_free_buf(outBuf) }

        let status = bytes.withUnsafeBytes { raw -> RornStatus in
            let ptr = raw.baseAddress?.assumingMemoryBound(to: CChar.self)
            return rorn_compile_to_rir(ptr, bytes.count, stripDebug ? 1 : 0, &outBuf)
        }

        guard status == RORN_OK else {
            throw RornBridgeError.status(code: Int32(status.rawValue), operation: "rorn_compile_to_rir")
        }

        guard let ptr = outBuf.ptr, outBuf.len > 0 else {
            return Data()
        }
        return Data(bytes: ptr, count: outBuf.len)
    }

    public static func emitC(_ src: String) throws -> String {
        try verifyAbiVersion()
        let bytes = Array(src.utf8)
        var outBuf = RornBuf(ptr: nil, len: 0, cap: 0)
        defer { rorn_free_buf(outBuf) }

        let status = bytes.withUnsafeBytes { raw -> RornStatus in
            let ptr = raw.baseAddress?.assumingMemoryBound(to: CChar.self)
            return rorn_emit_c(ptr, bytes.count, &outBuf)
        }

        guard status == RORN_OK else {
            throw RornBridgeError.status(code: Int32(status.rawValue), operation: "rorn_emit_c")
        }

        guard let ptr = outBuf.ptr, outBuf.len > 0 else {
            return ""
        }
        let data = Data(bytes: ptr, count: outBuf.len)
        guard let output = String(data: data, encoding: .utf8) else {
            throw RornBridgeError.invalidUtf8Output
        }
        return output
    }
}
