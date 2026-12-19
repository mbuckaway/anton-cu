//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@Suite(.serialized) struct UDSClientInvokeTests {
    @Test("maps an invoke error envelope to a typed request rejection")
    func invokeRejected() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .error(code: "deadline_exceeded", message: "The request took too long.")
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect {
            try await client.fetchStatus()
        } throws: { error in
            guard let clientError = error as? UDSClientError,
                  case let .requestRejected(code, message) = clientError else { return false }
            return code == "deadline_exceeded" && message == "The request took too long."
        }
    }

    @Test("rejects an invoke reply that echoes a different id")
    func invokeIDMismatch() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invokeEchoID = false
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.unexpectedReplyID) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a value-level failure to a typed request rejection")
    func valueLevelRejection() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .valueError(message: "Computer app access is off.")
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect {
            try await client.fetchStatus()
        } throws: { error in
            guard let clientError = error as? UDSClientError,
                  case let .requestRejected(code, message) = clientError else { return false }
            return code == nil && message == "Computer app access is off."
        }
    }

    @Test("rejects an invoke reply that omits the top-level ok")
    func missingTopLevelOK() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 1)
        configuration.invoke = .missingTopLevelOK
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.malformedReply(message: "The invoke reply has no ok field.")) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a reply with no value to a malformed-frame error")
    func missingValue() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .missingValue
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.malformedFrame) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a non-JSON reply frame to a malformed-frame error")
    func malformedFrame() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .malformedBody
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.malformedFrame) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a frame header with a zero or over-cap body length", arguments: [
        Data([0, 0, 0, 0]),
        Data([1, 0, 0x80, 0]),
    ])
    func frameHeaderRejected(header: Data) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .rawFrame(header)
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.malformedFrame) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a truncated reply frame to a connection-lost error")
    func truncatedReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .truncated
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.connectionLost) {
            try await client.fetchStatus()
        }
    }

    @Test("times out when the service accepts but never replies")
    func silentServiceTimesOut() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .silent
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client(receiveTimeout: 0.1)

        await #expect(throws: UDSClientError.timedOut) {
            try await client.fetchStatus()
        }
    }

    @Test("skips a reply frame without an id before the matching frame")
    func skipsIDlessFrame() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 2)
        configuration.sendIDlessFrame = true
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status.appCount == 2)
        await client.close()
    }

    @Test("cancels a pending reconnect and throws a typed cancellation")
    func cancellation() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client(maxAttempts: 4, retryDelay: .seconds(2))
        let task = Task { try await client.fetchStatus() }

        try await Task.sleep(for: .milliseconds(50))
        task.cancel()

        await #expect {
            try await task.value
        } throws: { error in
            (error as? UDSClientError) == .cancelled
        }
    }

    @Test("cancels before the first connect when the task is already cancelled")
    func cancelledBeforeConnect() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client()
        let task = Task {
            withUnsafeCurrentTask { $0?.cancel() }
            return try await client.fetchStatus()
        }

        await #expect {
            try await task.value
        } throws: { error in
            (error as? UDSClientError) == .cancelled
        }
    }
}
