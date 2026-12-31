//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics
import Foundation
@testable import ShellKit
import Testing

@MainActor
private final class TrackerTaskSink {
    private(set) var bodies: [@MainActor () async -> Void] = []

    func submit(_ body: @escaping @MainActor () async -> Void) -> Task<Void, Never>? {
        bodies.append(body)
        return nil
    }

    func run(at index: Int) async {
        guard bodies.indices.contains(index) else { return }
        await bodies[index]()
    }
}

@MainActor
private final class TrackerSleeper {
    private(set) var durations: [Duration] = []
    private let throwAfter: Int

    init(throwAfter: Int = .max) {
        self.throwAfter = throwAfter
    }

    func sleep(_ duration: Duration) async throws {
        durations.append(duration)
        if durations.count >= throwAfter {
            throw CancellationError()
        }
    }
}

@MainActor
struct SettingsWindowTrackerTests {
    private let screen = CGRect(x: 0, y: 0, width: 1440, height: 900)
    private let panelSize = CGSize(width: 320, height: 200)

    private func settingsWindow(pid: Int = 42, bounds: CGRect) -> [String: Any] {
        [
            kCGWindowOwnerPID as String: NSNumber(value: pid),
            kCGWindowBounds as String: bounds.dictionaryRepresentation,
        ]
    }

    private func makeTracker(
        windows: @escaping () -> [[String: Any]],
        bundleIdentifier: @escaping (pid_t) -> String? = { _ in "com.apple.systempreferences" },
        sleeper: TrackerSleeper = TrackerSleeper(),
        sink: TrackerTaskSink = TrackerTaskSink()
    ) -> SettingsWindowTracker {
        let dependencies = SettingsWindowTracker.Dependencies(
            windows: windows,
            bundleIdentifier: bundleIdentifier,
            screens: { [screen] },
            flipHeight: { screen.height },
            sleep: { try await sleeper.sleep($0) },
            runTask: { body in sink.submit(body) }
        )
        return SettingsWindowTracker(dependencies: dependencies)
    }

    @Test("centers the panel 16 points below the Settings window and flips to AppKit coordinates")
    func dockCentersSixteenPointsBelowSettings() {
        let settings = CGRect(x: 400, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [screen],
            flipHeight: screen.height
        )

        #expect(SettingsWindowDock.gap == 16)
        #expect(frame == CGRect(x: 440, y: 284, width: 320, height: 200))
    }

    @Test("uses the injected dock gap", arguments: [CGFloat(0), 8, 16, 64])
    func dockUsesInjectedGap(gap: CGFloat) {
        let settings = CGRect(x: 400, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [screen],
            flipHeight: screen.height,
            gap: gap
        )

        let expectedCGY = settings.maxY + gap
        #expect(frame.minY == screen.height - (expectedCGY + panelSize.height))
        #expect(frame.minX == 440)
    }

    @Test("clamps the panel inside the screen on every edge", arguments: [
        (CGRect(x: 1300, y: 100, width: 300, height: 200), CGRect(x: 1120, y: 384, width: 320, height: 200)),
        (CGRect(x: -200, y: 100, width: 300, height: 200), CGRect(x: 0, y: 384, width: 320, height: 200)),
        (CGRect(x: 400, y: 750, width: 400, height: 300), CGRect(x: 440, y: 0, width: 320, height: 200)),
    ])
    func dockClampsToScreenEdges(settings: CGRect, expected: CGRect) {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [screen],
            flipHeight: screen.height
        )

        #expect(frame == expected)
    }

    @Test("clamps to the screen origin when the panel is larger than the screen")
    func dockClampsWhenPanelExceedsScreen() {
        let large = CGSize(width: 2000, height: 1000)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: CGRect(x: 400, y: 100, width: 400, height: 300),
            panelSize: large,
            screens: [screen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 0, y: -100, width: 2000, height: 1000))
    }

    @Test("handles a second display and keeps the primary flip height", arguments: [
        (
            CGRect(x: 1440, y: 0, width: 800, height: 600),
            CGRect(x: 1500, y: 50, width: 400, height: 300),
            CGRect(x: 1540, y: 334, width: 320, height: 200)
        ),
        (
            CGRect(x: 0, y: -800, width: 1440, height: 800),
            CGRect(x: 400, y: -700, width: 400, height: 300),
            CGRect(x: 440, y: 1084, width: 320, height: 200)
        ),
    ])
    func dockHandlesMultiScreen(extraScreen: CGRect, settings: CGRect, expected: CGRect) {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [screen, extraScreen],
            flipHeight: screen.height
        )

        #expect(frame == expected)
    }

    @Test("finds the screen that contains the window center")
    func screenContainingUsesCenter() {
        let second = CGRect(x: 1440, y: 0, width: 800, height: 600)
        let inside = SettingsWindowDock.screenContaining(
            CGRect(x: 1500, y: 50, width: 400, height: 300), in: [screen, second]
        )
        let outside = SettingsWindowDock.screenContaining(
            CGRect(x: 3000, y: 3000, width: 10, height: 10), in: [screen, second]
        )

        #expect(inside == second)
        #expect(outside == nil)
    }

    @Test("centers the panel on the main screen when System Settings is missing")
    func dockFallsBackToCenteredWhenSettingsMissing() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: nil,
            panelSize: panelSize,
            screens: [screen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 560, y: 350, width: 320, height: 200))
    }

    @Test("centers the panel on the main screen when the Settings window is off every screen")
    func dockFallsBackToMainScreenForOffscreenSettings() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: CGRect(x: 5000, y: 5000, width: 400, height: 300),
            panelSize: panelSize,
            screens: [screen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 1120, y: 0, width: 320, height: 200))
    }

    @Test("uses the panel size as the fallback screen when no screens are provided")
    func dockHandlesEmptyScreens() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: nil,
            panelSize: panelSize,
            screens: [],
            flipHeight: 0
        )

        #expect(frame == CGRect(x: 0, y: -200, width: 320, height: 200))
    }

    @Test("matches the System Settings window by owner bundle identifier and bounds only")
    func matchesSettingsWindowWithoutTitle() {
        let other = settingsWindow(pid: 7, bounds: CGRect(x: 10, y: 10, width: 100, height: 100))
        let settings = settingsWindow(bounds: CGRect(x: 463, y: 123, width: 740, height: 738))
        var titled = settings
        titled[kCGWindowName as String] = NSNull()
        let bundle: (pid_t) -> String? = { pid in
            pid == 42 ? "com.apple.systempreferences" : "com.example.other"
        }

        let bounds = SystemSettingsWindow.bounds(in: [other, titled], bundleIdentifier: bundle)

        #expect(bounds == CGRect(x: 463, y: 123, width: 740, height: 738))
    }

    private func nilCaseWindows(_ name: String) -> [[String: Any]] {
        switch name {
        case "empty": return []
        case "otherProcess":
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 7),
                kCGWindowBounds as String: CGRect(x: 0, y: 0, width: 100, height: 100).dictionaryRepresentation,
            ]]
        case "noBounds":
            return [[kCGWindowOwnerPID as String: NSNumber(value: 42)]]
        default:
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 42),
                kCGWindowBounds as String: CGRect.zero.dictionaryRepresentation,
            ]]
        }
    }

    @Test("returns nil when no System Settings window is on screen", arguments: [
        "empty", "otherProcess", "noBounds", "zeroBounds",
    ])
    func returnsNilWithoutSettingsWindow(name: String) {
        let windows = nilCaseWindows(name)

        let bounds = SystemSettingsWindow.bounds(in: windows, bundleIdentifier: { pid in
            pid == 42 ? "com.apple.systempreferences" : "com.example.other"
        })

        #expect(bounds == nil)
    }

    @Test("starts polling immediately at 30 Hz and repositions on every tick")
    func startPollsImmediatelyAndUsesInjectedCadence() async {
        let sleeper = TrackerSleeper(throwAfter: 2)
        let sink = TrackerTaskSink()
        let windows = [settingsWindow(bounds: CGRect(x: 400, y: 100, width: 400, height: 300))]
        let tracker = makeTracker(windows: { windows }, sleeper: sleeper, sink: sink)
        var frames: [CGRect] = []

        tracker.start(panelSize: { self.panelSize }, reposition: { frames.append($0) })
        #expect(tracker.isTracking)
        #expect(sink.bodies.count == 1)
        await sink.run(at: 0)

        #expect(sleeper.durations == [.milliseconds(33), .milliseconds(33)])
        #expect(frames.count == 3)
        #expect(frames.allSatisfy { $0 == CGRect(x: 440, y: 284, width: 320, height: 200) })
    }

    @Test("repositions to the centered fallback when System Settings closes")
    func repositionsWhenSettingsCloses() {
        var calls = 0
        let settings = settingsWindow(bounds: CGRect(x: 400, y: 100, width: 400, height: 300))
        let tracker = makeTracker(windows: {
            defer { calls += 1 }
            return calls == 0 ? [settings] : []
        })
        var frames: [CGRect] = []

        tracker.start(panelSize: { self.panelSize }, reposition: { frames.append($0) })
        tracker.poll()

        #expect(frames == [
            CGRect(x: 440, y: 284, width: 320, height: 200),
            CGRect(x: 560, y: 350, width: 320, height: 200),
        ])
    }

    @Test("stop halts tracking and ignores further polls")
    func stopHaltsTrackingAndIgnoresPolls() async {
        let sleeper = TrackerSleeper(throwAfter: 2)
        let sink = TrackerTaskSink()
        let settings = settingsWindow(bounds: CGRect(x: 400, y: 100, width: 400, height: 300))
        let tracker = makeTracker(windows: { [settings] }, sleeper: sleeper, sink: sink)
        var frames: [CGRect] = []
        tracker.start(panelSize: { self.panelSize }, reposition: { frames.append($0) })
        #expect(frames.count == 1)

        tracker.stop()
        tracker.poll()
        await sink.run(at: 0)

        #expect(!tracker.isTracking)
        #expect(frames.count == 1)
        #expect(sleeper.durations.isEmpty)
    }

    @Test("uses the 30 Hz cadence by default")
    func defaultDependenciesUseThirtyHertzCadence() {
        let dependencies = SettingsWindowTracker.Dependencies()

        #expect(dependencies.interval == .milliseconds(33))
        #expect(dependencies.interval == .milliseconds(33))
    }
}
