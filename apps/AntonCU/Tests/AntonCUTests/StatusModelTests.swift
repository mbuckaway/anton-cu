//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import Foundation
import Testing

@MainActor
struct StatusModelTests {
    @Test("renders the runtime version and app count when the service answers")
    func rendersConnected() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 3))
        server.start()
        defer { server.stop() }
        let model = StatusModel(client: environment.client())

        await model.refresh()

        #expect(model.state == .connected(runtimeVersion: "0.7.10", appCount: 3))
        await model.close()
    }

    @Test("renders connected against the full 21-method, 14-capability hello reply")
    func rendersConnectedAgainstFullHelloReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try FakeRuntimeServer(environment: environment, configuration: .standard(appCount: 2))
        server.start()
        defer { server.stop() }
        let model = StatusModel(client: environment.client())

        await model.refresh()

        #expect(model.state == .connected(runtimeVersion: "0.7.10", appCount: 2))
        #expect(StatusText.connected(runtimeVersion: "0.7.10", appCount: 2) == "Connected · runtime 0.7.10 · 2 apps")
        await model.close()
    }

    @Test("renders the typed error when the service is unreachable")
    func rendersUnreachableError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = StatusModel(client: environment.client())

        await model.refresh()

        #expect(model.state == .failed(.serviceUnavailable(reason: .socketMissing)))
    }

    @Test("renders the typed error when the service answers with an error envelope")
    func rendersRequestRejection() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .error(code: "deadline_exceeded", message: "The request took too long.")
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let model = StatusModel(client: environment.client())

        await model.refresh()

        #expect(model.state == .failed(.requestRejected(
            code: "deadline_exceeded",
            message: "The request took too long."
        )))
        await model.close()
    }

    @Test("keeps the connecting state when the refresh is cancelled")
    func keepsConnectingWhenCancelled() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = StatusModel(client: environment.client(maxAttempts: 4, retryDelay: .seconds(2)))
        let task = Task { await model.refresh() }

        try await Task.sleep(for: .milliseconds(50))
        task.cancel()
        await task.value

        #expect(model.state == .connecting)
    }
}
