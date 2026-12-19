//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@Suite(.serialized) struct UDSClientHandshakeTests {
    @Test("maps a rejected handshake to a typed unauthorized error")
    func handshakeRejected() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloOK = false
        configuration.helloErrorCode = "unauthorized"
        configuration.helloErrorMessage = "Invalid token."
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect {
            try await client.fetchStatus()
        } throws: { error in
            guard let clientError = error as? UDSClientError,
                  case let .handshakeRejected(code, message) = clientError else { return false }
            return code == "unauthorized" && message == "Invalid token."
        }
    }

    @Test("rejects a hello reply that names a different protocol")
    func protocolMismatch() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloProtocol = "KimiCU-UDS-1"
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.protocolMismatch(
            expected: "ANTON-CU-UDS-1",
            actual: "KimiCU-UDS-1"
        )) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello reply without an explicit ok")
    func missingHelloOK() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloOK = nil
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.handshakeRejected(code: nil, message: nil)) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello reply that omits the protocol name")
    func missingProtocol() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloProtocol = nil
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.protocolMismatch(
            expected: "ANTON-CU-UDS-1",
            actual: "none"
        )) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects protocol versions other than 1", arguments: [0, 2])
    func unsupportedVersion(found: Int) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloVersion = found
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.unsupportedVersion(found: found)) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello reply that omits the protocol version")
    func missingVersion() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloVersion = nil
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.unsupportedVersion(found: nil)) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello reply with an unusable runtime version", arguments: [nil, ""] as [String?])
    func invalidRuntimeVersion(value: String?) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloRuntimeVersion = value
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect {
            try await client.fetchStatus()
        } throws: { error in
            guard let clientError = error as? UDSClientError,
                  case let .handshakeRejected(code, message) = clientError else { return false }
            return code == nil && message == "The hello reply has no runtime version."
        }
    }

    @Test("rejects a hello reply with an unusable session id", arguments: [nil, ""] as [String?])
    func invalidSessionID(value: String?) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloSessionID = value
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect {
            try await client.fetchStatus()
        } throws: { error in
            guard let clientError = error as? UDSClientError,
                  case let .handshakeRejected(code, message) = clientError else { return false }
            return code == nil && message == "The hello reply has no session id."
        }
    }

    @Test(
        "rejects a hello id that is wrong, missing, numeric or null",
        arguments: [HelloIDStyle.wrong, .missing, .number, .null]
    )
    func helloIDMismatch(style: HelloIDStyle) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloIDStyle = style
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.unexpectedReplyID) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello id that is neither a string nor a number")
    func helloIDUnreadable() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.helloIDStyle = .boolean
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.malformedFrame) {
            try await client.fetchStatus()
        }
    }
}
