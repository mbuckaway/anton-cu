//
// Copyright (c) 2026. All rights reserved.
//
import Darwin
import Foundation

public struct UDSClientConfiguration: Sendable {
    var socketPath: String
    var tokenPath: String
    var clientName: String = "AntonCU"
    var deadlineMilliseconds: Int = 5000
    var maxConnectAttempts: Int = 3
    var baseRetryDelay: Duration = .milliseconds(150)
    var maxRetryDelay: Duration = .seconds(2)
    var receiveTimeout: TimeInterval = 5

    public static var applicationDefault: UDSClientConfiguration {
        let directory = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/AntonCU", isDirectory: true)
        return UDSClientConfiguration(
            socketPath: directory.appendingPathComponent("runtime.sock").path,
            tokenPath: directory.appendingPathComponent("runtime.token").path
        )
    }

    func retryDelay(afterAttempt attempt: Int) -> Duration {
        min(baseRetryDelay * (1 << min(max(attempt - 1, 0), 16)), maxRetryDelay)
    }
}

struct Connection {
    let fileDescriptor: Int32
    let sessionID: String
    let runtimeVersion: String
}

public actor UDSClient {
    static let protocolName = "ANTON-CU-UDS-1"
    static let protocolVersion = 1
    private static let receiveChunkBytes = 65536
    private static let listAppsMethod = "list_apps"
    private static let requiredCapabilities = ["observation_contexts", "snapshot_binding", "supports_cancellation"]
    private let configuration: UDSClientConfiguration
    private var connection: Connection?
    private var frameBuffer = FrameBuffer()
    private var isServing = false
    private var waiters: [CheckedContinuation<Void, Never>] = []

    public init(configuration: UDSClientConfiguration) {
        self.configuration = configuration
    }

    func fetchStatus() async throws(UDSClientError) -> ServiceStatus {
        await acquire()
        defer { release() }
        return try await loadStatus()
    }

    public func close() {
        discardConnection()
    }

    func hasOpenConnection() -> Bool {
        connection != nil
    }

    func acquire() async {
        guard isServing else {
            isServing = true
            return
        }
        await withCheckedContinuation { waiters.append($0) }
    }

    func release() {
        guard let next = waiters.first else {
            isServing = false
            return
        }
        waiters.removeFirst()
        next.resume()
    }

    func loadStatus() async throws(UDSClientError) -> ServiceStatus {
        let connection = try await ensureConnection()
        let requestID = UUID().uuidString.lowercased()
        let request: [String: JSONValue] = [
            "type": .string("invoke"), "id": .string(requestID),
            "request_id": .string(UUID().uuidString.lowercased()),
            "session_id": .string(connection.sessionID), "method": .string(Self.listAppsMethod),
            "arguments": .object([:]), "deadline_ms": .number(Double(max(configuration.deadlineMilliseconds, 1))),
        ]
        do {
            try write(request, to: connection.fileDescriptor)
            let reply = try readInvokeReply(expectedID: requestID, from: connection.fileDescriptor)
            return try status(from: reply, runtimeVersion: connection.runtimeVersion)
        } catch {
            discardConnection()
            throw error
        }
    }

    func ensureConnection() async throws(UDSClientError) -> Connection {
        if let connection {
            return connection
        }
        let token = try readToken()
        let fileDescriptor = try await connectWithRetry()
        do {
            let requestID = UUID().uuidString.lowercased()
            let hello: [String: JSONValue] = [
                "type": .string("hello"), "id": .string(requestID), "protocol": .string(Self.protocolName),
                "versions": .array([.number(Double(Self.protocolVersion))]),
                "client_name": .string(configuration.clientName), "token": .string(token),
            ]
            try write(hello, to: fileDescriptor)
            let body = try readFrame(from: fileDescriptor)
            let reply = try decode(HelloReply.self, from: body)
            guard reply.id == .string(requestID) else { throw UDSClientError.unexpectedReplyID }
            let verified = try verifiedConnection(from: reply, fileDescriptor: fileDescriptor)
            connection = verified
            return verified
        } catch let error as UDSClientError {
            _ = Darwin.close(fileDescriptor)
            frameBuffer.reset()
            throw error
        } catch {
            _ = Darwin.close(fileDescriptor)
            frameBuffer.reset()
            throw .malformedFrame
        }
    }

    func connectWithRetry() async throws(UDSClientError) -> Int32 {
        var attempt = 1
        while true {
            if Task.isCancelled {
                throw .cancelled
            }
            do {
                return try UnixSocket.connect(to: configuration.socketPath, timeout: configuration.receiveTimeout)
            } catch {
                guard attempt < configuration.maxConnectAttempts else { throw map(error) }
                do {
                    try await Task.sleep(for: configuration.retryDelay(afterAttempt: attempt))
                } catch {
                    throw .cancelled
                }
                attempt += 1
            }
        }
    }

    private func readToken() throws(UDSClientError) -> String {
        guard let data = FileManager.default.contents(atPath: configuration.tokenPath),
              let raw = String(data: data, encoding: .utf8) else { throw .tokenUnavailable }
        let token = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty else { throw .tokenUnavailable }
        return token
    }

    private func verifiedConnection(
        from reply: HelloReply, fileDescriptor: Int32
    ) throws(UDSClientError) -> Connection {
        guard reply.ok == true else { throw .handshakeRejected(code: reply.errorCode, message: reply.error) }
        guard reply.protocolName == Self.protocolName else {
            throw .protocolMismatch(expected: Self.protocolName, actual: reply.protocolName ?? "none")
        }
        guard reply.version == Self.protocolVersion else { throw .unsupportedVersion(found: reply.version) }
        guard let sessionID = reply.sessionID, !sessionID.isEmpty else {
            throw .handshakeRejected(code: nil, message: "The hello reply has no session id.")
        }
        guard let runtimeVersion = reply.runtimeVersion, !runtimeVersion.isEmpty else {
            throw .handshakeRejected(code: nil, message: "The hello reply has no runtime version.")
        }
        if let context = reply.observationContext, UUID(uuidString: context) == nil {
            throw .invalidObservationContext(value: context)
        }
        let negotiated = reply.capabilities ?? [:]
        let missing = Self.requiredCapabilities.filter { negotiated[$0] != true }
        guard missing.isEmpty else { throw .missingCapabilities(missing) }
        return Connection(fileDescriptor: fileDescriptor, sessionID: sessionID, runtimeVersion: runtimeVersion)
    }

    func readInvokeReply(expectedID: String, from fileDescriptor: Int32) throws(UDSClientError) -> InvokeReply {
        while true {
            let body = try readFrame(from: fileDescriptor)
            let reply = try decode(InvokeReply.self, from: body)
            guard let replyID = reply.id else { continue }
            guard replyID == .string(expectedID) else { throw .unexpectedReplyID }
            return reply
        }
    }

    func status(from reply: InvokeReply, runtimeVersion: String) throws(UDSClientError) -> ServiceStatus {
        if reply.ok == false {
            throw .requestRejected(code: reply.errorCode, message: reply.error ?? reply.value?.error)
        }
        guard reply.ok == true else { throw .malformedReply(message: "The invoke reply has no ok field.") }
        guard let value = reply.value else { throw .malformedFrame }
        guard value.ok != false else { throw .requestRejected(code: reply.errorCode, message: value.error) }
        return ServiceStatus(runtimeVersion: runtimeVersion, appCount: value.apps.count)
    }

    func readFrame(from fileDescriptor: Int32) throws(UDSClientError) -> Data {
        while true {
            if let body = try frameBuffer.next() {
                return body
            }
            let chunk: Data
            do {
                chunk = try UnixSocket.readSome(from: fileDescriptor, maxBytes: Self.receiveChunkBytes)
            } catch {
                throw map(error)
            }
            frameBuffer.append(chunk)
        }
    }

    func write<T: Encodable>(_ message: T, to fileDescriptor: Int32) throws(UDSClientError) {
        let body: Data
        do { body = try JSONEncoder().encode(message) } catch { throw .malformedFrame }
        do {
            try UnixSocket.write(FrameCodec.frame(for: body), to: fileDescriptor)
        } catch {
            throw map(error)
        }
    }

    func decode<T: Decodable>(_ type: T.Type, from body: Data) throws(UDSClientError) -> T {
        do { return try JSONDecoder().decode(type, from: body) } catch { throw .malformedFrame }
    }

    func map(_ error: UnixSocketError) -> UDSClientError {
        switch error {
        case .timedOut: .timedOut
        case .connectionClosed: .connectionLost
        case let .connectFailed(code): .serviceUnavailable(reason: ConnectFailure(code: code))
        case .pathTooLong: .serviceUnavailable(reason: .system(code: ENAMETOOLONG))
        case .createFailed, .sendFailed, .receiveFailed: .connectionLost
        }
    }

    func discardConnection() {
        if let connection {
            _ = Darwin.close(connection.fileDescriptor)
            self.connection = nil
        }
        frameBuffer.reset()
    }
}
