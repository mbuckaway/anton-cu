//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

/// The 4-byte little-endian length prefix and the 8 MiB body cap.
enum FrameCodec {
    static let maxBodyBytes = 8 * 1024 * 1024

    static func frame(for body: Data) -> Data {
        var result = Data()
        let length = UInt32(body.count).littleEndian
        withUnsafeBytes(of: length) { result.append(contentsOf: $0) }
        result.append(body)
        return result
    }
}

/// Collects socket chunks and returns one complete frame at a time.
struct FrameBuffer {
    private var bytes: [UInt8] = []

    mutating func append(_ chunk: Data) {
        bytes.append(contentsOf: chunk)
    }

    mutating func next() throws(UDSClientError) -> Data? {
        guard bytes.count >= 4 else { return nil }
        let length = Int(bytes[0]) | Int(bytes[1]) << 8 | Int(bytes[2]) << 16 | Int(bytes[3]) << 24
        guard length > 0, length <= FrameCodec.maxBodyBytes else {
            throw .malformedFrame
        }
        guard bytes.count >= 4 + length else { return nil }
        let body = Data(bytes[4 ..< (4 + length)])
        bytes.removeFirst(4 + length)
        return body
    }

    mutating func reset() {
        bytes.removeAll(keepingCapacity: false)
    }
}

/// The `id` field is echoed as a string or a number, so keep both.
enum WireID: Decodable, Equatable, Sendable {
    case string(String)
    case number(Int)

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let value = try? container.decode(String.self) {
            self = .string(value)
        } else if let value = try? container.decode(Int.self) {
            self = .number(value)
        } else {
            throw DecodingError.dataCorruptedError(
                in: container,
                debugDescription: "The id is not a string or a number."
            )
        }
    }
}

struct HelloRequest: Encodable, Sendable {
    let type = "hello"
    let id: String
    let protocolName: String
    let versions: [Int]
    let clientName: String
    let token: String

    enum CodingKeys: String, CodingKey {
        case type, id, versions, token
        case protocolName = "protocol"
        case clientName = "client_name"
    }
}

struct HelloReply: Decodable, Sendable {
    let id: WireID?
    let ok: Bool?
    let protocolName: String?
    let version: Int?
    let runtimeVersion: String?
    let sessionID: String?
    let observationContext: String?
    let capabilities: [String: Bool]?
    let error: String?
    let errorCode: String?

    enum CodingKeys: String, CodingKey {
        case id, ok, version, error, capabilities
        case protocolName = "protocol"
        case runtimeVersion = "runtime_version"
        case sessionID = "session_id"
        case observationContext = "observation_context"
        case errorCode = "error_code"
    }
}

struct EmptyArguments: Encodable, Sendable {}

struct InvokeRequest: Encodable, Sendable {
    let type = "invoke"
    let id: String
    let requestID: String
    let sessionID: String
    let method: String
    let arguments: EmptyArguments
    let deadlineMS: Int

    enum CodingKeys: String, CodingKey {
        case type, id, method, arguments
        case requestID = "request_id"
        case sessionID = "session_id"
        case deadlineMS = "deadline_ms"
    }
}

struct InvokeReply: Decodable, Sendable {
    let id: WireID?
    let ok: Bool?
    let requestID: String?
    let sessionID: String?
    let value: ListAppsValue?
    let error: String?
    let errorCode: String?

    enum CodingKeys: String, CodingKey {
        case id, ok, value, error
        case requestID = "request_id"
        case sessionID = "session_id"
        case errorCode = "error_code"
    }
}

struct ListAppsValue: Decodable, Sendable, Equatable {
    let ok: Bool?
    let apps: [AppEntry]
    let error: String?
}

struct AppEntry: Decodable, Sendable, Equatable {
    let name: String?
    let bundleID: String?
    let pid: Int?
    let isRunning: Bool?

    enum CodingKeys: String, CodingKey {
        case name, pid
        case bundleID = "bundle_id"
        case isRunning = "is_running"
    }
}

struct ServiceStatus: Equatable, Sendable {
    let runtimeVersion: String
    let appCount: Int
}
