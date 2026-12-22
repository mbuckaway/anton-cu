//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct RecordingHudModelTests {
    @Test(
        "computes the elapsed label from started_at_ms as mm:ss",
        arguments: [
            (Int64(-5000), "00:00"),
            (Int64(0), "00:00"),
            (Int64(999), "00:00"),
            (Int64(1000), "00:01"),
            (Int64(59000), "00:59"),
            (Int64(60000), "01:00"),
            (Int64(252_000), "04:12"),
            (Int64(1_800_000), "30:00"),
            (Int64(2_400_000), "30:00"),
        ]
    )
    func elapsedLabel(offsetMs: Int64, expected: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON)],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(UInt64(Int64(HUDFixture.startedAtMs) + offsetMs))
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        #expect(model.elapsedText == expected)
        #expect(server.adminRequestCount(op: "recording.status") == 1)
    }

    @Test("decodes state, session id and start time from recording.status")
    func decodesStatus() {
        let live = RecordingStatus(json: .object([
            "ok": .bool(true),
            "state": .string("recording"),
            "session_id": .string("session-1"),
            "started_at_ms": .number(1_700_000_000_000),
        ]))
        #expect(live.state == "recording")
        #expect(live.isLive)
        #expect(live.sessionID == "session-1")
        #expect(live.startedAtMs == 1_700_000_000_000)

        let idle = RecordingStatus(json: .object([
            "ok": .bool(true),
            "state": .string("idle"),
        ]))
        #expect(idle.state == "idle")
        #expect(idle.isLive == false)
        #expect(idle.sessionID == nil)
        #expect(idle.startedAtMs == nil)

        let missing = RecordingStatus(json: nil)
        #expect(missing.state == "idle")
        #expect(missing.isLive == false)

        let malformedStart = RecordingStatus(json: .object([
            "state": .string("recording"),
            "started_at_ms": .string("not-a-number"),
        ]))
        #expect(malformedStart.isLive)
        #expect(malformedStart.startedAtMs == nil)
    }

    @Test("keeps the last live state when a status refresh fails")
    func failedRefreshKeepsState() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON), .error("unauthorized")],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        #expect(model.isLive)
        await model.refreshStatus()

        #expect(server.adminRequestCount(op: "recording.status") == 2)
        #expect(model.statusError == .unauthorized)
        #expect(model.isLive)
        #expect(model.sessionID == FakeRuntimeConfiguration.sessionID)
    }

    @Test("ignores actions without a live session and unknown test ids")
    func ignoresInactiveActions() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [:])
        defer { server.stop() }
        let model = RecordingHudModel(client: environment.client())
        defer { model.stopDisplayTimer() }

        await model.handle("stop-recording")
        await model.handle("confirm-discard")
        await model.handle("hud-grip")
        await model.handle("unknown-control")
        model.tick()

        #expect(model.elapsedText == "00:00")
        #expect(server.adminRequestCount(op: "recording.stop") == 0)
        #expect(server.adminRequestCount(op: "recording.discard") == 0)
        #expect(server.adminRequestCount(op: "recording.status") == 0)
        #expect(model.statusError == nil)
        #expect(model.mode == .recording)
    }

    @Test("surfaces a failed stop and keeps the live session visible")
    func failedStopKeepsLive() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON)],
            "recording.stop": [.error("unauthorized")],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        await model.handle("stop-recording")

        #expect(server.adminRequestCount(op: "recording.stop") == 1)
        #expect(server.adminRequestCount(op: "recording.status") == 1)
        #expect(model.statusError == .unauthorized)
        #expect(model.isLive)
        #expect(model.sessionID == FakeRuntimeConfiguration.sessionID)
    }

    @Test("surfaces a failed discard and keeps the confirmation open")
    func failedDiscardKeepsConfirm() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON)],
            "recording.discard": [.error("unauthorized")],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }

        await model.refreshStatus()
        await model.handle("discard-recording")
        await model.handle("confirm-discard")

        #expect(server.adminRequestCount(op: "recording.discard") == 1)
        #expect(server.adminRequestCount(op: "recording.status") == 1)
        #expect(model.statusError == .unauthorized)
        #expect(model.isLive)
        #expect(model.mode == .discardConfirm)
    }

    @Test("notifies the host when liveness and confirmation state change")
    func notifiesHost() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try HUDFixture.makeServer(environment, admin: [
            "recording.status": [.ok(HUDFixture.liveJSON), .ok(HUDFixture.idleJSON)],
        ])
        defer { server.stop() }
        let clock = HUDTestClock(HUDFixture.startedAtMs)
        let model = HUDFixture.makeModel(environment, clock: clock)
        defer { model.stopDisplayTimer() }
        var liveChanges: [Bool] = []
        var modeChanges: [RecordingHudMode] = []
        model.onLiveChanged = { liveChanges.append($0) }
        model.onModeChanged = { modeChanges.append($0) }

        await model.refreshStatus()
        await model.handle("discard-recording")
        await model.handle("cancel-discard")
        await model.refreshStatus()

        #expect(liveChanges == [true, false])
        #expect(modeChanges == [.discardConfirm, .recording])
    }
}
