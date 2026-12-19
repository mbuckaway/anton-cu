//
import Darwin
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@Suite(.serialized) struct UDSClientTransportTests {
    @Test("completes hello and list_apps and returns the runtime version and app count")
    func smokeHelloAndListApps() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 3))
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status == ServiceStatus(runtimeVersion: "0.7.10", appCount: 3))
        await client.close()
    }

    @Test("sends the documented hello and invoke wire fields")
    func wireContract() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 2))
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status.appCount == 2)
        let hello = try #require(server.request(ofType: "hello"))
        #expect(hello["protocol"] as? String == UDSClient.protocolName)
        #expect(hello["versions"] as? [Int] == [1])
        #expect(hello["client_name"] as? String == "AntonCU")
        #expect(hello["token"] as? String == environment.token)
        let invoke = try #require(server.request(ofType: "invoke"))
        let deadline = try #require(invoke["deadline_ms"] as? Int)
        let arguments = try #require(invoke["arguments"] as? [String: Any])
        let requestID = try #require(invoke["request_id"] as? String)
        #expect(invoke["method"] as? String == "list_apps")
        #expect(deadline > 0)
        #expect(arguments.isEmpty)
        #expect(!requestID.isEmpty)
        #expect(invoke["session_id"] as? String == FakeRuntimeConfiguration.sessionID)
        await client.close()
    }

    @Test("returns a zero app count when the service lists no apps")
    func emptyAppList() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 0))
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status == ServiceStatus(runtimeVersion: "0.7.10", appCount: 0))
        await client.close()
    }

    @Test("reuses one connection for later refreshes")
    func reusesConnection() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 1))
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let first = try await client.fetchStatus()
        let second = try await client.fetchStatus()

        #expect(first == second)
        #expect(server.requestCount(ofType: "hello") == 1)
        #expect(server.requestCount(ofType: "invoke") == 2)
        await client.close()
    }

    @Test("throws a typed error when the runtime token is missing")
    func missingToken() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        try environment.removeToken()
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 1))
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.tokenUnavailable) {
            try await client.fetchStatus()
        }
    }

    @Test("throws a typed error when the runtime token file is empty")
    func emptyToken() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        try Data().write(to: URL(fileURLWithPath: environment.tokenPath))
        let client = environment.client()

        await #expect(throws: UDSClientError.tokenUnavailable) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a missing socket to a typed socket-missing error")
    func socketMissing() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client()

        await #expect(throws: UDSClientError.serviceUnavailable(reason: .socketMissing)) {
            try await client.fetchStatus()
        }
    }

    @Test("maps a refused connection to a typed connection-refused error")
    func connectionRefused() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        try TestSocket.makeRefused(at: environment.socketPath)
        let client = environment.client()

        await #expect(throws: UDSClientError.serviceUnavailable(reason: .connectionRefused)) {
            try await client.fetchStatus()
        }
    }

    @Test("maps an over-long socket path to a typed system failure")
    func socketPathTooLong() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let longName = String(repeating: "a", count: 200)
        let longPath = environment.directory.appendingPathComponent(longName).path
        let client = UDSClient(configuration: UDSClientConfiguration(
            socketPath: longPath,
            tokenPath: environment.tokenPath,
            maxConnectAttempts: 1
        ))

        await #expect(throws: UDSClientError.serviceUnavailable(reason: .system(code: ENAMETOOLONG))) {
            try await client.fetchStatus()
        }
    }

    @Test("retries with backoff until the service appears")
    func retriesUntilServiceStarts() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client(maxAttempts: 4, retryDelay: .milliseconds(30))

        async let pending = client.fetchStatus()
        try await Task.sleep(for: .milliseconds(40))
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 1))
        server.start()
        defer { server.stop() }

        let status = try await pending

        #expect(status.appCount == 1)
        await client.close()
    }

    @Test("fails with the socket-missing error once the reconnect budget is spent")
    func boundedReconnects() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client(maxAttempts: 2, retryDelay: .milliseconds(5))

        await #expect(throws: UDSClientError.serviceUnavailable(reason: .socketMissing)) {
            try await client.fetchStatus()
        }
    }

    @Test("a second caller waits while the first retries, then shares the connection")
    func secondCallerWaitsDuringRetry() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client(maxAttempts: 4, retryDelay: .milliseconds(150))

        async let first = client.fetchStatus()
        try await Task.sleep(for: .milliseconds(20))
        async let second = client.fetchStatus()
        try await Task.sleep(for: .milliseconds(50))
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 1))
        server.start()
        defer { server.stop() }

        let firstStatus = try await first
        let secondStatus = try await second

        #expect(firstStatus.appCount == 1)
        #expect(secondStatus.appCount == 1)
        #expect(server.requestCount(ofType: "hello") == 1)
        #expect(server.requestCount(ofType: "invoke") == 2)
        await client.close()
    }
}
