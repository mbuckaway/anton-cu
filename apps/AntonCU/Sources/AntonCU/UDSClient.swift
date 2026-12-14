//
// Copyright (c) 2026. All rights reserved.
//
import Darwin
import Foundation

struct UDSClientConfiguration: Sendable {
    var socketPath: String
    var tokenPath: String
    var clientName: String = "AntonCU"
    var deadlineMilliseconds: Int = 5000
    var maxConnectAttempts: Int = 3
    var baseRetryDelay: Duration = .milliseconds(150)
    var maxRetryDelay: Duration = .seconds(2)
    var receiveTimeout: TimeInterval = 5

    static var applicationDefault: UDSClientConfiguration {
        let directory = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/AntonCU", isDirectory: true)
        return UDSClientConfiguration(
            socketPath: directory.appendingPathComponent("runtime.sock").path,
            tokenPath: directory.appendingPathComponent("runtime.token").path
        )
    }

    func retryDelay(afterAttempt attempt: Int) -> Duration {
        let exponent = min(max(attempt - 1, 0), 16)
        return min(baseRetryDelay * (1 << exponent), maxRetryDelay)
    }
}

private struct Connection {
    let fileDescriptor: Int32
    let sessionID: String
    let runtimeVersion: String
}

/// Lazily connects, completes `hello`, then sends `invoke list_apps`.
actor UDSClient {
    static let protocolName = "ANTON-CU-UDS-1"
    static let protocolVersion = 1

    private static let receiveChunkBytes = 65536
    private static let listAppsMethod = "list_apps"
    private static let requiredCapabilities = [
        "observation_contexts",
        "snapshot_binding",
        "supports_cancellation",
    ]

    private let configuration: UDSClientConfiguration
    private var connection: Connection?
    private var frameBuffer = FrameBuffer()
    private var isServing = false
    private var waiters: [CheckedContinuation<Void, Never>] = []

    init(configuration: UDSClientConfiguration) {
        self.configuration = configuration
    }

    func fetchStatus() async throws(UDSClientError) -> ServiceStatus {
        await acquire()
        defer { release() }
        return try await loadStatus()
    }

    func close() {
        discardConnection()
    }

    private func acquire() async {
        if !isServing {
            isServing = true
            return
        }
        await withCheckedContinuation { continuation in
            waiters.append(continuation)
        }
    }

    private func release() {
        guard !waiters.isEmpty else {
            isServing = false
            return
        }
        let next = waiters.removeFirst()
        next.resume()
    }

    private func loadStatus() async throws(UDSClientError) -> ServiceStatus {
        let connection = try await ensureConnection()
        let request = InvokeRequest(
            id: UUID().uuidString.lowercased(),
            requestID: UUID().uuidString.lowercased(),
            sessionID: connection.sessionID,
            method: Self.listAppsMethod,
            arguments: EmptyArguments(),
            deadlineMS: max(configuration.deadlineMilliseconds, 1)
        )
        do {
            try write(request, to: connection.fileDescriptor)
            let reply = try readInvokeReply(expectedID: request.id, from: connection.fileDescriptor)
            return try status(from: reply, runtimeVersion: connection.runtimeVersion)
        } catch {
            discardConnection()
            throw error
        }
    }

    private func ensureConnection() async throws(UDSClientError) -> Connection {
        if let connection {
            return connection
        }
        let token = try readToken()
        let fileDescriptor = try await connectWithRetry()
        do {
            let hello = HelloRequest(
                id: UUID().uuidString.lowercased(),
                protocolName: Self.protocolName,
                versions: [Self.protocolVersion],
                clientName: configuration.clientName,
                token: token
            )
            try write(hello, to: fileDescriptor)
            let reply = try readHelloReply(expectedID: hello.id, from: fileDescriptor)
            let verified = try verifiedConnection(from: reply, fileDescriptor: fileDescriptor)
            connection = verified
            return verified
        } catch {
            _ = Darwin.close(fileDescriptor)
            frameBuffer.reset()
            throw error
        }
    }

    private func connectWithRetry() async throws(UDSClientError) -> Int32 {
        var attempt = 1
        while true {
            if Task.isCancelled {
                throw .cancelled
            }
            do {
                return try UnixSocket.connect(to: configuration.socketPath, timeout: configuration.receiveTimeout)
            } catch {
                guard attempt < configuration.maxConnectAttempts else {
                    throw map(error)
                }
                try await pause(for: configuration.retryDelay(afterAttempt: attempt))
                attempt += 1
            }
        }
    }

    private func pause(for duration: Duration) async throws(UDSClientError) {
        do {
            try await Task.sleep(for: duration)
        } catch {
            throw .cancelled
        }
    }

    private func readToken() throws(UDSClientError) -> String {
        guard let data = FileManager.default.contents(atPath: configuration.tokenPath),
              let raw = String(data: data, encoding: .utf8)
        else {
            throw .tokenUnavailable
        }
        let token = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty else {
            throw .tokenUnavailable
        }
        return token
    }

    private func readHelloReply(expectedID: String, from fileDescriptor: Int32) throws(UDSClientError) -> HelloReply {
        let body = try readFrame(from: fileDescriptor)
        let reply = try decode(HelloReply.self, from: body)
        guard reply.id == .string(expectedID) else {
            throw .unexpectedReplyID
        }
        return reply
    }

    private func verifiedConnection(
        from reply: HelloReply,
        fileDescriptor: Int32
    ) throws(UDSClientError) -> Connection {
        guard reply.ok == true else {
            throw .handshakeRejected(code: reply.errorCode, message: reply.error)
        }
        guard reply.protocolName == Self.protocolName else {
            throw .protocolMismatch(expected: Self.protocolName, actual: reply.protocolName ?? "none")
        }
        guard reply.version == Self.protocolVersion else {
            throw .unsupportedVersion(found: reply.version)
        }
        guard let sessionID = reply.sessionID, !sessionID.isEmpty else {
            throw .handshakeRejected(code: nil, message: "The hello reply has no session id.")
        }
        guard let runtimeVersion = reply.runtimeVersion, !runtimeVersion.isEmpty else {
            throw .handshakeRejected(code: nil, message: "The hello reply has no runtime version.")
        }
        try verifyObservationContext(reply.observationContext)
        try verifyCapabilities(reply.capabilities)
        return Connection(
            fileDescriptor: fileDescriptor,
            sessionID: sessionID,
            runtimeVersion: runtimeVersion
        )
    }

    private func readInvokeReply(
        expectedID: String,
        from fileDescriptor: Int32
    ) throws(UDSClientError) -> InvokeReply {
        while true {
            let body = try readFrame(from: fileDescriptor)
            let reply = try decode(InvokeReply.self, from: body)
            guard let replyID = reply.id else {
                continue
            }
            guard replyID == .string(expectedID) else {
                throw .unexpectedReplyID
            }
            return reply
        }
    }

    private func status(from reply: InvokeReply, runtimeVersion: String) throws(UDSClientError) -> ServiceStatus {
        if reply.ok == false {
            throw .requestRejected(code: reply.errorCode, message: reply.error ?? reply.value?.error)
        }
        guard reply.ok == true else {
            throw .malformedReply(message: "The invoke reply has no ok field.")
        }
        guard let value = reply.value else {
            throw .malformedFrame
        }
        guard value.ok != false else {
            throw .requestRejected(code: reply.errorCode, message: value.error)
        }
        return ServiceStatus(runtimeVersion: runtimeVersion, appCount: value.apps.count)
    }

    private func readFrame(from fileDescriptor: Int32) throws(UDSClientError) -> Data {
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

    private func write<T: Encodable>(_ message: T, to fileDescriptor: Int32) throws(UDSClientError) {
        let body = try encode(message)
        do {
            try UnixSocket.write(FrameCodec.frame(for: body), to: fileDescriptor)
        } catch {
            throw map(error)
        }
    }

    private func encode<T: Encodable>(_ message: T) throws(UDSClientError) -> Data {
        do {
            return try JSONEncoder().encode(message)
        } catch {
            throw .malformedFrame
        }
    }

    private func decode<T: Decodable>(_ type: T.Type, from body: Data) throws(UDSClientError) -> T {
        do {
            return try JSONDecoder().decode(type, from: body)
        } catch {
            throw .malformedFrame
        }
    }

    private func map(_ error: UnixSocketError) -> UDSClientError {
        switch error {
        case .timedOut:
            return .timedOut
        case .connectionClosed:
            return .connectionLost
        case let .connectFailed(code):
            return .serviceUnavailable(reason: ConnectFailure(code: code))
        case .pathTooLong:
            return .serviceUnavailable(reason: .system(code: ENAMETOOLONG))
        case .createFailed, .sendFailed, .receiveFailed:
            return .connectionLost
        }
    }

    private func discardConnection() {
        if let connection {
            _ = Darwin.close(connection.fileDescriptor)
            self.connection = nil
        }
        frameBuffer.reset()
    }
}

extension UDSClient {
    /// A supplied observation context must be a UUID; an absent one is allowed (runbook §1.2).
    private func verifyObservationContext(_ value: String?) throws(UDSClientError) {
        guard let value else { return }
        guard UUID(uuidString: value) != nil else {
            throw .invalidObservationContext(value: value)
        }
    }

    /// The negotiated map must carry the three capabilities the shell depends on (runbook §1.2).
    private func verifyCapabilities(_ capabilities: [String: Bool]?) throws(UDSClientError) {
        let negotiated = capabilities ?? [:]
        let missing = Self.requiredCapabilities.filter { negotiated[$0] != true }
        guard missing.isEmpty else {
            throw .missingCapabilities(missing)
        }
    }
}
