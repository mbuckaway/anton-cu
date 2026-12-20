//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum FrameCodec {
    static let maxBodyBytes = 8 * 1024 * 1024

    static func frame(for body: Data) -> Data {
        var result = Data()
        var length = UInt32(body.count).littleEndian
        withUnsafeBytes(of: length) { result.append(contentsOf: $0) }
        result.append(body)
        return result
    }
}

struct FrameBuffer {
    private var bytes: [UInt8] = []

    mutating func append(_ chunk: Data) {
        bytes.append(contentsOf: chunk)
    }

    mutating func next() throws(UDSClientError) -> Data? {
        guard bytes.count >= 4 else { return nil }
        let length = Int(bytes[0]) | Int(bytes[1]) << 8 | Int(bytes[2]) << 16 | Int(bytes[3]) << 24
        guard length > 0, length <= FrameCodec.maxBodyBytes else { throw .malformedFrame }
        guard bytes.count >= 4 + length else { return nil }
        let body = Data(bytes[4 ..< (4 + length)])
        bytes.removeFirst(4 + length)
        return body
    }

    mutating func reset() {
        bytes.removeAll(keepingCapacity: false)
    }
}

public enum WireID: Decodable, Equatable, Sendable {
    case string(String)
    case number(Int)

    public init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let value = try? container.decode(String.self) {
            self = .string(value)
        } else if let value = try? container.decode(Int.self) {
            self = .number(value)
        } else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Bad id.")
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
struct ServiceStatus: Equatable, Sendable {
    let runtimeVersion: String
    let appCount: Int
}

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

public enum JSONValue: Equatable, Sendable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    public subscript(_ key: String) -> JSONValue? {
        guard case let .object(object) = self else { return nil }
        return object[key]
    }

    public var string: String? {
        guard case let .string(value) = self else { return nil }
        return value
    }

    public var bool: Bool? {
        guard case let .bool(value) = self else { return nil }
        return value
    }

    public var array: [JSONValue]? {
        guard case let .array(value) = self else { return nil }
        return value
    }
}

extension JSONValue: Codable {
    public init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let value = try? container.decode(Bool.self) {
            self = .bool(value)
        } else if let value = try? container.decode(Int.self) {
            self = .number(Double(value))
        } else if let value = try? container.decode(Double.self) {
            self = .number(value)
        } else if let value = try? container.decode(String.self) {
            self = .string(value)
        } else if let value = try? container.decode([JSONValue].self) {
            self = .array(value)
        } else if let value = try? container.decode([String: JSONValue].self) {
            self = .object(value)
        } else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Bad JSON.")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .null: try container.encodeNil()
        case let .bool(value): try container.encode(value)
        case let .number(value):
            if value.rounded() == value, abs(value) < Double(Int64.max) {
                try container.encode(Int64(value))
            } else {
                try container.encode(value)
            }
        case let .string(value): try container.encode(value)
        case let .array(value): try container.encode(value)
        case let .object(value): try container.encode(value)
        }
    }
}

struct AdminRequest: Encodable, Sendable {
    let type = "admin"
    let adminVersion = 1
    let op: String
    let id: String
    let sessionID: String
    let args: [String: JSONValue]

    enum CodingKeys: String, CodingKey {
        case type, op, id, args
        case adminVersion = "admin_version"
        case sessionID = "session_id"
    }
}

struct AdminReply: Decodable, Equatable, Sendable {
    let id: WireID?
    let ok: Bool?
    let value: JSONValue?
    let error: String?
    let errorCode: String?

    enum CodingKeys: String, CodingKey {
        case id, ok, value, error
        case errorCode = "error_code"
    }
}
