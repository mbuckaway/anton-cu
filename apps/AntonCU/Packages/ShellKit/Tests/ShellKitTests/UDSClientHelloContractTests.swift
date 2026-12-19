//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

/// The runbook §1.2 observation-context and negotiated-capability gates.
@Suite(.serialized) struct UDSClientHelloContractTests {
    @Test(
        "rejects a hello reply whose observation context is not a UUID",
        arguments: ["not-a-uuid", "", "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1-extra"]
    )
    func invalidObservationContext(value: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 1)
        configuration.helloObservationContext = value
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.invalidObservationContext(value: value)) {
            try await client.fetchStatus()
        }
    }

    @Test("accepts a hello reply that omits the observation context")
    func acceptsMissingObservationContext() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 2)
        configuration.helloObservationContext = nil
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status == ServiceStatus(runtimeVersion: "0.7.10", appCount: 2))
        await client.close()
    }

    @Test(
        "rejects a hello reply that does not negotiate a required capability",
        arguments: ["observation_contexts", "snapshot_binding", "supports_cancellation"]
    )
    func missingRequiredCapability(name: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 1)
        configuration.helloCapabilities?[name] = false
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.missingCapabilities([name])) {
            try await client.fetchStatus()
        }
    }

    @Test("rejects a hello reply with no capability map")
    func missingCapabilityMap() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 1)
        configuration.helloCapabilities = nil
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: UDSClientError.missingCapabilities([
            "observation_contexts",
            "snapshot_binding",
            "supports_cancellation",
        ])) {
            try await client.fetchStatus()
        }
    }

    @Test("ignores an unknown capability key")
    func ignoresUnknownCapability() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration.standard(appCount: 2)
        configuration.helloCapabilities?["future_feature"] = true
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let status = try await client.fetchStatus()

        #expect(status.appCount == 2)
        await client.close()
    }

    @Test("the fake advertises the real 21 methods, 14 capabilities and a context UUID")
    func fakeAdvertisesRealHelloReply() {
        #expect(FakeRuntimeConfiguration.methods == [
            "list_apps", "list_windows", "get_window", "launch_app", "get_app_state",
            "get_window_state", "activate_window", "click", "type_text", "press_key",
            "scroll", "set_value", "perform_secondary_action", "select_text", "drag",
            "paste", "drag_paths", "debug_tap", "subscribe_system_state",
            "get_system_state", "unsubscribe_system_state",
        ])
        #expect(FakeRuntimeConfiguration.methods.count == 21)
        #expect(FakeRuntimeConfiguration.capabilities.count == 14)
        #expect(FakeRuntimeConfiguration.capabilities["requires_approval_token"] == false)
        #expect(FakeRuntimeConfiguration.capabilities["observation_contexts"] == true)
        #expect(FakeRuntimeConfiguration.capabilities["snapshot_binding"] == true)
        #expect(FakeRuntimeConfiguration.capabilities["supports_cancellation"] == true)
        #expect(
            UUID(uuidString: FakeRuntimeConfiguration.observationContext)
                == UUID(uuidString: "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1")
        )
    }
}
