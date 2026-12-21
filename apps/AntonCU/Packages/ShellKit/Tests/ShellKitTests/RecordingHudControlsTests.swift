//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import SwiftUI
import Testing

@MainActor
final class HUDTestClock {
    var value: UInt64

    init(_ value: UInt64) {
        self.value = value
    }
}

@MainActor
private func hostedSize(of view: some View) -> CGSize {
    _ = NSApplication.shared
    let hosting = NSHostingView(rootView: view)
    hosting.layoutSubtreeIfNeeded()
    return hosting.fittingSize
}

enum HUDFixture {
    static let liveJSON = """
    {"ok":true,"state":"recording",
     "session_id":"\(FakeRuntimeConfiguration.sessionID)","started_at_ms":1700000000000}
    """
    static let idleJSON = #"{"ok":true,"state":"idle"}"#
    static let stopJSON = """
    {"ok":true,"session_id":"\(FakeRuntimeConfiguration.sessionID)",
     "started_at_ms":1700000000000,"ended_at_ms":1700000005000}
    """
    static let discardJSON = """
    {"ok":true,"session_id":"\(FakeRuntimeConfiguration.sessionID)"}
    """
    static let startedAtMs: UInt64 = 1_700_000_000_000

    static func makeServer(
        _ environment: TestEnvironment,
        admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @MainActor
    static func makeModel(
        _ environment: TestEnvironment,
        clock: HUDTestClock,
        tickInterval: Duration = .seconds(1)
    ) -> RecordingHudModel {
        RecordingHudModel(
            client: environment.client(),
            now: { clock.value },
            tickInterval: tickInterval
        )
    }
}

@MainActor
@Suite(.serialized) struct RecordingHudControlsTests {
    @Test("rec15_hud_controls")
    func rec15_hud_controls() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [
                .ok(HUDFixture.liveJSON), .ok(HUDFixture.idleJSON),
                .ok(HUDFixture.liveJSON), .ok(HUDFixture.idleJSON),
            ],
            "recording.stop": [.ok(HUDFixture.stopJSON)],
            "recording.discard": [.ok(HUDFixture.discardJSON)],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }

        assertInitialControls(model, server: server)
        await assertLiveRefresh(model, server: server, clock: clock)
        try await assertStopFlow(model, server: server)
        try await assertDiscardFlow(model, server: server)
    }

    private func assertInitialControls(_ model: RecordingHudModel, server: FakeRuntimeServer) {
        #expect(model.controls.map(\.testID) == [
            "recording-hud", "hud-grip", "recording-timer", "stop-recording",
            "discard-recording", "cancel-discard", "confirm-discard",
        ])
        #expect(!model.controls.contains { $0.testID == "start-recording" })
        #expect(!model.controls.contains { $0.a11y.contains("start-recording") })
        #expect(model.isLive == false)
        #expect(model.sessionID == nil)
        #expect(model.startedAtMs == nil)
        #expect(model.elapsedText == "00:00")
        #expect(server.adminRequestCount(op: "recording.status") == 0)
    }

    private func assertLiveRefresh(
        _ model: RecordingHudModel, server: FakeRuntimeServer, clock: HUDTestClock
    ) async {
        await model.refreshStatus()
        #expect(server.adminRequestCount(op: "recording.status") == 1)
        #expect(model.isLive)
        #expect(model.sessionID == FakeRuntimeConfiguration.sessionID)
        #expect(model.startedAtMs == HUDFixture.startedAtMs)

        clock.value = HUDFixture.startedAtMs + 252_000
        model.tick()
        model.tick()
        model.tick()
        #expect(model.elapsedText == "04:12")
        #expect(server.adminRequestCount(op: "recording.status") == 1)

        let wireBeforeDiscard = server.requestCount(ofType: "admin")
        await model.handle("discard-recording")
        #expect(model.mode == .discardConfirm)
        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == true)
        #expect(server.requestCount(ofType: "admin") == wireBeforeDiscard)

        await model.handle("cancel-discard")
        #expect(model.mode == .recording)
        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == false)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == false)
        #expect(model.isLive)
        #expect(model.sessionID == FakeRuntimeConfiguration.sessionID)
        #expect(server.requestCount(ofType: "admin") == wireBeforeDiscard)
    }

    private func assertStopFlow(
        _ model: RecordingHudModel, server: FakeRuntimeServer
    ) async throws {
        await model.handle("stop-recording")
        #expect(server.adminRequestCount(op: "recording.stop") == 1)
        let stopRequest = try #require(server.adminRequest(op: "recording.stop"))
        let stopArgs = try #require(stopRequest["args"] as? [String: Any])
        #expect(stopArgs["session_id"] as? String == FakeRuntimeConfiguration.sessionID)
        #expect(server.adminRequestCount(op: "recording.status") == 2)
        #expect(model.isLive == false)
        #expect(model.sessionID == nil)
        #expect(model.startedAtMs == nil)
        #expect(model.elapsedText == "00:00")
        #expect(model.mode == .recording)
    }

    private func assertDiscardFlow(
        _ model: RecordingHudModel, server: FakeRuntimeServer
    ) async throws {
        await model.refreshStatus()
        #expect(model.isLive)
        await model.handle("discard-recording")
        #expect(model.mode == .discardConfirm)
        await model.handle("confirm-discard")
        #expect(server.adminRequestCount(op: "recording.discard") == 1)
        let discardRequest = try #require(server.adminRequest(op: "recording.discard"))
        let discardArgs = try #require(discardRequest["args"] as? [String: Any])
        #expect(discardArgs["session_id"] as? String == FakeRuntimeConfiguration.sessionID)
        #expect(discardArgs["confirm"] as? Bool == true)
        #expect(server.adminRequestCount(op: "recording.status") == 4)
        #expect(model.isLive == false)
        #expect(model.mode == .recording)
    }

    @Test("the 1 Hz display timer ticks locally without a per-tick recording.status")
    func displayTimerTicksLocally() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON)],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock, tickInterval: .milliseconds(5))
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        #expect(server.adminRequestCount(op: "recording.status") == 1)
        clock.value = HUDFixture.startedAtMs + 3000
        try await Task.sleep(for: .milliseconds(40))
        #expect(model.displayTickCount >= 1)
        #expect(model.elapsedText == "00:03")
        #expect(server.adminRequestCount(op: "recording.status") == 1)
    }

    @Test("renders the pill at 319x42 and the confirmation card at width 360")
    func rendersPillAndConfirmationSizes() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON)],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }
        await model.refreshStatus()

        let pillSize = hostedSize(of: RecordingHudView(model: model))
        #expect(pillSize == CGSize(width: 319, height: 42))

        await model.handle("discard-recording")
        let confirmSize = hostedSize(of: RecordingHudView(model: model))
        #expect(confirmSize.width == 360)
        #expect(confirmSize.height > 42)

        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        )
        #expect(!viewSource.contains("start-recording"))
    }

    @Test(
        "the view applies each frozen accessibility identifier",
        arguments: [
            "recording-hud", "hud-grip", "recording-timer", "stop-recording",
            "discard-recording", "cancel-discard", "confirm-discard",
        ]
    )
    func viewAppliesFrozenIdentifiers(identifier: String) throws {
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        )
        #expect(viewSource.contains("Route.recordingHud.identifier(\"\(identifier)\")"))
    }

    @Test("the HUD source carries no start control")
    func noStartControlInSource() throws {
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        )
        let modelSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudModel.swift"
        )
        #expect(!viewSource.contains("start-recording"))
        #expect(!modelSource.contains("start-recording"))
    }
}
