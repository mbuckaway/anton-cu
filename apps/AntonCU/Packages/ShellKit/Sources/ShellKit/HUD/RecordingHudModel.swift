//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

public enum RecordingHudMode: String, Equatable, Sendable {
    case recording
    case discardConfirm = "discard-confirm"
}

struct RecordingHudPillState: Equatable, Sendable {
    let isHitTestable: Bool
    let isFocusable: Bool
    let isAccessibilityHidden: Bool

    init(mode: RecordingHudMode) {
        let confirming = mode == .discardConfirm
        isHitTestable = !confirming
        isFocusable = !confirming
        isAccessibilityHidden = confirming
    }
}

struct RecordingStatus: Equatable, Sendable {
    let state: String
    let sessionID: String?
    let startedAtMs: UInt64?

    var isLive: Bool {
        state == "recording"
    }

    init(json: JSONValue?) {
        state = json?["state"]?.string ?? "idle"
        sessionID = json?["session_id"]?.string
        startedAtMs = json?["started_at_ms"]?.milliseconds
    }
}

private extension JSONValue {
    var milliseconds: UInt64? {
        guard case let .number(value) = self, value >= 0, value <= Double(UInt64.max) else {
            return nil
        }
        return UInt64(value.rounded())
    }
}

@MainActor
@Observable
public final class RecordingHudModel {
    private static let maximumDisplayedSeconds: UInt64 = 1800
    private static let millisecondsPerSecond: UInt64 = 1000

    private let client: UDSClient
    private let now: () -> UInt64
    private let tickInterval: Duration
    private let displaySleep: @Sendable (Duration) async throws -> Void
    private var timerTask: Task<Void, Never>?

    public private(set) var isLive = false
    private(set) var sessionID: String?
    private(set) var startedAtMs: UInt64?
    private(set) var elapsedText = "00:00"
    private(set) var statusError: AdminError?
    private(set) var displayTickCount = 0
    public private(set) var mode: RecordingHudMode

    @ObservationIgnored public var onLiveChanged: ((Bool) -> Void)?
    @ObservationIgnored public var onModeChanged: ((RecordingHudMode) -> Void)?

    public var isDiscardConfirmOpen: Bool {
        mode == .discardConfirm
    }

    var pillState: RecordingHudPillState {
        RecordingHudPillState(mode: mode)
    }

    public init(
        client: UDSClient,
        mode: RecordingHudMode = .recording,
        now: @escaping () -> UInt64 = {
            UInt64(Date().timeIntervalSince1970 * 1000)
        },
        tickInterval: Duration = .seconds(1),
        displaySleep: @escaping @Sendable (Duration) async throws -> Void = {
            try await Task.sleep(for: $0)
        }
    ) {
        self.client = client
        self.mode = mode
        self.now = now
        self.tickInterval = tickInterval
        self.displaySleep = displaySleep
    }

    public func refreshStatus() async {
        do {
            let reply = try await client.admin(op: "recording.status", args: nil)
            apply(RecordingStatus(json: reply.value))
        } catch {
            statusError = error
        }
    }

    public func handle(_ testID: String) async {
        switch testID {
        case "stop-recording":
            await stopRecording()
        case "discard-recording":
            setMode(.discardConfirm)
        case "cancel-discard":
            setMode(.recording)
        case "confirm-discard":
            await confirmDiscard()
        default:
            break
        }
    }

    func tick() {
        displayTickCount += 1
        updateElapsed()
    }

    func startDisplayTimer() {
        stopDisplayTimer()
        let interval = tickInterval
        let sleep = displaySleep
        timerTask = Task { [weak self] in
            while !Task.isCancelled {
                do {
                    try await sleep(interval)
                } catch {
                    return
                }
                guard let self, self.isLive else { return }
                self.tick()
            }
        }
    }

    func stopDisplayTimer() {
        timerTask?.cancel()
        timerTask = nil
    }

    private func stopRecording() async {
        guard isLive, let sessionID else { return }
        do {
            _ = try await client.admin(op: "recording.stop", args: ["session_id": .string(sessionID)])
            await refreshStatus()
        } catch {
            statusError = error
        }
    }

    private func confirmDiscard() async {
        guard let sessionID else { return }
        do {
            _ = try await client.admin(op: "recording.discard", args: [
                "session_id": .string(sessionID),
                "confirm": .bool(true),
            ])
            setMode(.recording)
            await refreshStatus()
        } catch {
            statusError = error
        }
    }

    private func apply(_ status: RecordingStatus) {
        statusError = nil
        let wasLive = isLive
        isLive = status.isLive
        if status.isLive {
            sessionID = status.sessionID
            startedAtMs = status.startedAtMs
            updateElapsed()
            startDisplayTimer()
        } else {
            sessionID = nil
            startedAtMs = nil
            elapsedText = Self.formatElapsed(milliseconds: 0)
            stopDisplayTimer()
            setMode(.recording)
        }
        if wasLive != isLive {
            onLiveChanged?(isLive)
        }
    }

    private func setMode(_ newMode: RecordingHudMode) {
        guard mode != newMode else { return }
        mode = newMode
        onModeChanged?(newMode)
    }

    private func updateElapsed() {
        guard let startedAtMs else {
            elapsedText = Self.formatElapsed(milliseconds: 0)
            return
        }
        let current = now()
        let elapsed = current > startedAtMs ? current - startedAtMs : 0
        elapsedText = Self.formatElapsed(milliseconds: elapsed)
    }

    static func formatElapsed(milliseconds: UInt64) -> String {
        let seconds = min(milliseconds / millisecondsPerSecond, maximumDisplayedSeconds)
        return Duration.seconds(Int64(seconds))
            .formatted(.time(pattern: .minuteSecond(padMinuteToLength: 2)))
    }

    var texts: [TextSpec] {
        ["recording.hud.a11y", "recording.consent.title", "recording.consent.body",
         "recording.consent.limit", "recording.consent.filters", "recording.discard-confirm.body"]
            .map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.recordingHud
        let confirming = mode == .discardConfirm
        return [
            ctl(r, "recording-hud", "group", "panel", "recording.hud"),
            ctl(r, "hud-grip", "button", "icon-button", "recording.grip"),
            ctl(r, "recording-timer", "status", "text", "recording.timer"),
            ctl(r, "stop-recording", "button", "icon-button", "recording.stop"),
            ctl(r, "discard-recording", "button", "icon-button", "recording.discard"),
            ctl(r, "cancel-discard", "button", "button", "recording.cancel-discard", vis: confirming),
            ctl(r, "confirm-discard", "button", "button", "recording.confirm-discard", vis: confirming),
        ]
    }
}
