//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

/// Lifecycle guards for the fake UDS server used by the ShellKit tests.
///
/// A stopped server must never accept a connection meant for a later server. Before the fix,
/// `stop()` closed the listener while a queued `serve()` could still reach `accept()`; Darwin
/// then handed the freed descriptor number to the next test's listener, and the stale `serve()`
/// answered that test's client with its own configuration — the cross-suite flake seen in CI.
@Suite(.serialized) struct FakeRuntimeServerLifecycleTests {
    @Test("a stopped server never accepts another server's connection")
    func stoppedServerNeverAcceptsAnotherServersConnection() async throws {
        // 1. A server whose serve() is parked before accept(), then stopped.
        let staleEnvironment = try TestEnvironment()
        defer { staleEnvironment.cleanup() }
        let stale = try FakeRuntimeServer(environment: staleEnvironment, configuration: .standard(appCount: 1))
        let gate = DispatchSemaphore(value: 0)
        stale.serveGate = gate
        stale.start()
        stale.stop()

        // 2. A later server binds its own socket. On Darwin the lowest free descriptor is reused,
        //    so on the unfixed code the freed listener number now names this new listener.
        let liveEnvironment = try TestEnvironment()
        defer { liveEnvironment.cleanup() }
        var liveConfiguration = FakeRuntimeConfiguration()
        liveConfiguration.invoke = .missingValue
        let live = try FakeRuntimeServer(environment: liveEnvironment, configuration: liveConfiguration)

        // 3. Release the stale serve() while only the later server's listener exists. The later
        //    server's own accept loop has not started yet.
        gate.signal()
        try await Task.sleep(for: .milliseconds(150))

        // 4. Probe the later server's socket. If the stopped server reaches accept() it answers
        //    with its own configuration (ServiceStatus appCount 1); if not, nothing replies and
        //    the probe times out.
        let probe = liveEnvironment.client(receiveTimeout: 1)
        do {
            let status = try await probe.fetchStatus()
            Issue.record("the stopped server accepted the connection and replied: \(status)")
        } catch {
            // Expected: no server is accepting on the later server's listener yet.
        }

        // Drain the unused later server: starting it consumes the probe's connection and EOF
        // ends its serve(), closing the listener.
        live.start()
        live.stop()

        // 5. The later server serves its own client normally in a fresh environment.
        let servedEnvironment = try TestEnvironment()
        defer { servedEnvironment.cleanup() }
        var servedConfiguration = FakeRuntimeConfiguration()
        servedConfiguration.invoke = .missingValue
        let served = try FakeRuntimeServer(environment: servedEnvironment, configuration: servedConfiguration)
        served.start()
        defer { served.stop() }
        let client = servedEnvironment.client()
        await #expect(throws: UDSClientError.malformedFrame) {
            try await client.fetchStatus()
        }
    }
}
