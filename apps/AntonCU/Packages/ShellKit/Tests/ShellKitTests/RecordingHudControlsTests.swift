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

/// Deterministic replacement for the display timer's `Task.sleep`, so a tick happens only when
/// the test drives it (no wall-clock dependency).
@MainActor
final class HUDTickDriver {
    private var pending: CheckedContinuation<Void, Error>?
    private(set) var isWaiting = false

    func sleep(_ interval: Duration) async throws {
        _ = interval
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                pending = continuation
                isWaiting = true
            }
        } onCancel: {
            Task { @MainActor in self.cancel() }
        }
    }

    func tick() {
        let continuation = pending
        pending = nil
        isWaiting = false
        continuation?.resume()
    }

    func cancel() {
        let continuation = pending
        pending = nil
        isWaiting = false
        continuation?.resume(throwing: CancellationError())
    }
}

/// Poll a main-actor predicate with short hops; never asserts on the sleep duration itself.
@MainActor
private func waitUntil(
    _ condition: () -> Bool,
    attempts: Int = 400,
    step: Duration = .milliseconds(5)
) async throws {
    for _ in 0 ..< attempts {
        if condition() {
            return
        }
        try await Task.sleep(for: step)
    }
}

@MainActor
private func hostedSize(of view: some View) -> CGSize {
    _ = NSApplication.shared
    let hosting = NSHostingView(rootView: view)
    hosting.layoutSubtreeIfNeeded()
    return hosting.fittingSize
}

@MainActor
private func hudDummyClient() -> UDSClient {
    let configuration = UDSClientConfiguration(
        socketPath: "/tmp/antoncu-hud-absent.sock",
        tokenPath: "/tmp/antoncu-hud-absent.token"
    )
    return UDSClient(configuration: configuration)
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
        tickInterval: Duration = .seconds(1),
        tickDriver: HUDTickDriver? = nil
    ) -> RecordingHudModel {
        let sleep: @Sendable (Duration) async throws -> Void
        if let tickDriver {
            sleep = { _ in try await tickDriver.sleep(.zero) }
        } else {
            sleep = { try await Task.sleep(for: $0) }
        }
        return RecordingHudModel(
            client: environment.client(),
            now: { clock.value },
            tickInterval: tickInterval,
            displaySleep: sleep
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
        let driver = HUDTickDriver()
        let model = HUDFixture.makeModel(environment, clock: clock, tickDriver: driver)
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        #expect(server.adminRequestCount(op: "recording.status") == 1)
        try await waitUntil { driver.isWaiting }
        clock.value = HUDFixture.startedAtMs + 3000
        driver.tick()
        try await waitUntil { model.displayTickCount == 1 }
        #expect(model.displayTickCount == 1)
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

    @Test(
        "hides the pill from accessibility and makes it inert while confirming discard",
        arguments: [
            (RecordingHudMode.recording, false, true, true),
            (RecordingHudMode.discardConfirm, true, false, false),
        ]
    )
    func pillStatePerMode(
        mode: RecordingHudMode, hidden: Bool, focusable: Bool, hitTestable: Bool
    ) {
        let state = RecordingHudPillState(mode: mode)
        #expect(state.isAccessibilityHidden == hidden)
        #expect(state.isFocusable == focusable)
        #expect(state.isHitTestable == hitTestable)
    }

    @Test("the open discard confirmation hides the pill from accessibility")
    func discardConfirmHidesPill() async {
        let model = RecordingHudModel(client: hudDummyClient())
        await model.handle("discard-recording")
        let confirming = model.pillState
        await model.handle("cancel-discard")
        let recording = model.pillState
        #expect(confirming == RecordingHudPillState(mode: .discardConfirm))
        #expect(recording == RecordingHudPillState(mode: .recording))
    }

    @Test("binds pill accessibility, focus and hit testing to the model pill state")
    func pillStateBindings() throws {
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        )
        #expect(viewSource.contains(".accessibilityHidden(model.pillState.isAccessibilityHidden)"))
        #expect(viewSource.contains(".disabled(!model.pillState.isFocusable)"))
        #expect(viewSource.contains(".allowsHitTesting(model.pillState.isHitTestable)"))
    }

    @Test("the model exposes all seven frozen accessibility identifiers")
    func modelExposesFrozenAccessibilityIdentifiers() {
        let model = RecordingHudModel(client: hudDummyClient())
        #expect(model.controls.map(\.a11y) == [
            "anton-cu.recording-hud.recording-hud",
            "anton-cu.recording-hud.hud-grip",
            "anton-cu.recording-hud.recording-timer",
            "anton-cu.recording-hud.stop-recording",
            "anton-cu.recording-hud.discard-recording",
            "anton-cu.recording-hud.cancel-discard",
            "anton-cu.recording-hud.confirm-discard",
        ])
    }

    @Test(
        "maps mode transitions to the focused control",
        arguments: [
            (RecordingHudMode?.none, RecordingHudMode.recording, String?.none),
            (RecordingHudMode?.none, RecordingHudMode.discardConfirm, "cancel-discard"),
            (RecordingHudMode?.some(.recording), RecordingHudMode.discardConfirm, "cancel-discard"),
            (RecordingHudMode?.some(.discardConfirm), RecordingHudMode.recording, "discard-recording"),
            (RecordingHudMode?.some(.recording), RecordingHudMode.recording, nil),
        ]
    )
    func focusTransitions(previous: RecordingHudMode?, current: RecordingHudMode, expected: String?) {
        #expect(RecordingHudFocus.target(previous: previous, current: current) == expected)
    }

    @Test("cancelling discard restores focus to discard-recording")
    func cancelDiscardRestoresFocus() async {
        let model = RecordingHudModel(client: hudDummyClient())
        await model.handle("discard-recording")
        let presentedFocus = RecordingHudFocus.target(previous: .recording, current: model.mode)
        await model.handle("cancel-discard")
        let restoredFocus = RecordingHudFocus.target(previous: .discardConfirm, current: model.mode)
        #expect(presentedFocus == "cancel-discard")
        #expect(restoredFocus == "discard-recording")
    }

    @Test("binds discard-recording as a focus target")
    func discardRecordingFocusBinding() throws {
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        )
        #expect(viewSource.contains(".focused($focusedControl, equals: \"discard-recording\")"))
    }
}
