//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics
import Foundation
@testable import ShellKit
import Testing

// swiftlint:disable file_length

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
// swiftlint:disable:next type_body_length
struct SettingsWindowTrackerTests {
    private let screen = CGRect(x: 0, y: 0, width: 1440, height: 900)
    private let panelSize = CGSize(width: 320, height: 200)

    private var visibleScreen: SettingsScreenGeometry {
        SettingsScreenGeometry(frame: screen, visibleFrame: screen)
    }

    private func settingsWindow(pid: Int = 42, layer: Int = 0, bounds: CGRect) -> [String: Any] {
        [
            kCGWindowOwnerPID as String: NSNumber(value: pid),
            kCGWindowLayer as String: NSNumber(value: layer),
            kCGWindowBounds as String: bounds.dictionaryRepresentation,
        ]
    }

    private func makeTracker(
        windows: @escaping () -> [[String: Any]],
        bundleIdentifier: @escaping (pid_t) -> String? = { _ in "com.apple.systempreferences" },
        screens: [SettingsScreenGeometry]? = nil,
        sleeper: TrackerSleeper = TrackerSleeper(),
        sink: TrackerTaskSink = TrackerTaskSink()
    ) -> SettingsWindowTracker {
        let geometry = screens ?? [visibleScreen]
        let dependencies = SettingsWindowTracker.Dependencies(
            windows: windows,
            bundleIdentifier: bundleIdentifier,
            screens: { geometry },
            flipHeight: { self.screen.height },
            sleep: { try await sleeper.sleep($0) },
            runTask: { body in sink.submit(body) }
        )
        return SettingsWindowTracker(dependencies: dependencies)
    }

    @Test("docks the panel to the right of the Settings window with a 16 point gap")
    func dockPlacesPanelRightOfSettings() {
        let settings = CGRect(x: 400, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(SettingsWindowDock.gap == 16)
        #expect(frame == CGRect(x: 816, y: 600, width: 320, height: 200))
    }

    @Test("docks to the left when the left side has more room")
    func dockPlacesPanelLeftWhenMoreRoom() {
        let settings = CGRect(x: 1000, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 664, y: 600, width: 320, height: 200))
    }

    @Test("breaks an equal-room tie to the right")
    func dockBreaksTieToRight() {
        let settings = CGRect(x: 520, y: 100, width: 400, height: 300)

        let side = SettingsWindowDock.dockSide(
            settingsCG: settings, panelWidth: panelSize.width,
            visibleFrame: screen
        )
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(side == .right)
        #expect(frame == CGRect(x: 936, y: 600, width: 320, height: 200))
    }

    @Test("uses the injected dock gap", arguments: [CGFloat(0), 8, 16, 64])
    func dockUsesInjectedGap(gap: CGFloat) {
        let settings = CGRect(x: 400, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height,
            gap: gap
        )

        #expect(frame.minX == settings.maxX + gap)
        #expect(frame.minY == screen.height - (settings.minY + panelSize.height))
    }

    @Test("top-aligns to the Settings window and clamps inside the visible frame", arguments: [
        (
            CGRect(x: 0, y: 25, width: 1440, height: 850),
            CGRect(x: 400, y: 0, width: 400, height: 300),
            CGRect(x: 816, y: 675, width: 320, height: 200)
        ),
        (
            CGRect(x: 0, y: 25, width: 1440, height: 850),
            CGRect(x: 400, y: 700, width: 400, height: 150),
            CGRect(x: 816, y: 25, width: 320, height: 200)
        ),
    ])
    func dockClampsVerticallyToVisibleFrame(
        visible: CGRect, settings: CGRect, expected: CGRect
    ) {
        let geometry = SettingsScreenGeometry(frame: screen, visibleFrame: visible)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [geometry],
            flipHeight: screen.height
        )

        #expect(frame == expected)
    }

    @Test("clamps horizontally into a narrow visible frame")
    func dockClampsHorizontallyWhenNeitherSideFits() {
        let narrow = CGRect(x: 0, y: 0, width: 500, height: 900)
        let geometry = SettingsScreenGeometry(frame: screen, visibleFrame: narrow)
        let settings = CGRect(x: 50, y: 100, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [geometry],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 180, y: 600, width: 320, height: 200))
    }

    @Test("clamps to the screen origin when the panel is larger than the screen")
    func dockClampsWhenPanelExceedsScreen() {
        let large = CGSize(width: 2000, height: 1000)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: CGRect(x: 400, y: 100, width: 400, height: 300),
            panelSize: large,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 0, y: -100, width: 2000, height: 1000))
    }

    @Test("handles a second display and keeps the primary flip height", arguments: [
        (
            SettingsScreenGeometry(
                frame: CGRect(x: 1440, y: 0, width: 800, height: 600),
                visibleFrame: CGRect(x: 1440, y: 0, width: 800, height: 600)
            ),
            CGRect(x: 1500, y: 50, width: 400, height: 300),
            CGRect(x: 1916, y: 650, width: 320, height: 200)
        ),
        (
            SettingsScreenGeometry(
                frame: CGRect(x: 0, y: -800, width: 1440, height: 800),
                visibleFrame: CGRect(x: 0, y: -800, width: 1440, height: 800)
            ),
            CGRect(x: 400, y: -700, width: 400, height: 300),
            CGRect(x: 816, y: 1400, width: 320, height: 200)
        ),
    ])
    func dockHandlesMultiScreen(
        extraScreen: SettingsScreenGeometry, settings: CGRect, expected: CGRect
    ) {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen, extraScreen],
            flipHeight: screen.height
        )

        #expect(frame == expected)
    }

    @Test("uses each display's own visible frame when docking")
    func dockUsesDisplayVisibleFrame() {
        let second = SettingsScreenGeometry(
            frame: CGRect(x: 1440, y: 0, width: 800, height: 600),
            visibleFrame: CGRect(x: 1440, y: 25, width: 800, height: 550)
        )
        let settings = CGRect(x: 1500, y: 50, width: 400, height: 300)

        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings,
            panelSize: panelSize,
            screens: [visibleScreen, second],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 1916, y: 650, width: 320, height: 200))
    }

    @Test("finds the screen that contains the window center")
    func screenContainingUsesCenter() {
        let second = SettingsScreenGeometry(
            frame: CGRect(x: 1440, y: 0, width: 800, height: 600),
            visibleFrame: CGRect(x: 1440, y: 0, width: 800, height: 600)
        )
        let inside = SettingsWindowDock.screenContaining(
            CGRect(x: 1500, y: 50, width: 400, height: 300), in: [visibleScreen, second]
        )
        let outside = SettingsWindowDock.screenContaining(
            CGRect(x: 3000, y: 3000, width: 10, height: 10), in: [visibleScreen, second]
        )

        #expect(inside == second)
        #expect(outside == nil)
    }

    @Test("finds the screen with the largest intersection when the center is off screen")
    func screenContainingUsesLargestIntersection() {
        let second = SettingsScreenGeometry(
            frame: CGRect(x: 1440, y: 0, width: 800, height: 600),
            visibleFrame: CGRect(x: 1440, y: 0, width: 800, height: 600)
        )
        let straddling = CGRect(x: 1400, y: 100, width: 400, height: 300)

        let found = SettingsWindowDock.screenContaining(straddling, in: [visibleScreen, second])

        #expect(found == second)
    }

    @Test("centers the panel in the main visible frame when System Settings is missing")
    func dockFallsBackToCenteredWhenSettingsMissing() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: nil,
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 560, y: 350, width: 320, height: 200))
    }

    @Test("centers the panel in the main visible frame when the Settings window is off every screen")
    func dockFallsBackToMainScreenForOffscreenSettings() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: CGRect(x: 5000, y: 5000, width: 400, height: 300),
            panelSize: panelSize,
            screens: [visibleScreen],
            flipHeight: screen.height
        )

        #expect(frame == CGRect(x: 560, y: 350, width: 320, height: 200))
    }

    @Test("keeps the rectangle screen overload and the CG display helpers")
    func rectangleScreenOverloadAndDisplayHelpers() {
        let settings = CGRect(x: 400, y: 100, width: 400, height: 300)
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settings, panelSize: panelSize, screens: [screen], flipHeight: screen.height
        )
        let found = SettingsWindowDock.screenContaining(settings, in: [screen])

        #expect(frame == CGRect(x: 816, y: 600, width: 320, height: 200))
        #expect(found == screen)
        #expect(SettingsWindowTracker.primaryScreenHeight() >= 0)
        #expect(SettingsWindowTracker.screenFramesCG().count == SettingsWindowTracker.screenGeometryCG().count)
    }

    @Test("default dependencies produce a frame of the requested panel size")
    func defaultDependenciesProduceDockFrame() {
        let tracker = SettingsWindowTracker()

        let frame = tracker.dockFrame(panelSize: panelSize)

        #expect(frame.size == panelSize)
    }

    @Test("uses the panel size as the fallback screen when no screens are provided")
    func dockHandlesEmptyScreens() {
        let frame = SettingsWindowDock.computeDock(
            settingsCG: nil,
            panelSize: panelSize,
            screens: [SettingsScreenGeometry](),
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

    @Test("chooses the largest layer-0 System Settings window")
    func choosesLargestLayerZeroWindow() {
        let small = settingsWindow(bounds: CGRect(x: 10, y: 10, width: 200, height: 200))
        let panel = settingsWindow(layer: 3, bounds: CGRect(x: 20, y: 20, width: 900, height: 900))
        let main = settingsWindow(bounds: CGRect(x: 463, y: 123, width: 740, height: 738))
        let other = settingsWindow(pid: 7, bounds: CGRect(x: 0, y: 0, width: 1200, height: 900))
        let bundle: (pid_t) -> String? = { pid in
            pid == 42 ? "com.apple.systempreferences" : "com.example.other"
        }

        let bounds = SystemSettingsWindow.bounds(
            in: [small, panel, other, main], bundleIdentifier: bundle
        )

        #expect(bounds == CGRect(x: 463, y: 123, width: 740, height: 738))
    }

    private func nilCaseWindows(_ name: String) -> [[String: Any]] {
        switch name {
        case "empty": return []
        case "otherProcess":
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 7),
                kCGWindowLayer as String: NSNumber(value: 0),
                kCGWindowBounds as String: CGRect(x: 0, y: 0, width: 100, height: 100).dictionaryRepresentation,
            ]]
        case "noBounds":
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 42),
                kCGWindowLayer as String: NSNumber(value: 0),
            ]]
        case "wrongLayer":
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 42),
                kCGWindowLayer as String: NSNumber(value: 3),
                kCGWindowBounds as String: CGRect(x: 0, y: 0, width: 200, height: 200).dictionaryRepresentation,
            ]]
        default:
            return [[
                kCGWindowOwnerPID as String: NSNumber(value: 42),
                kCGWindowLayer as String: NSNumber(value: 0),
                kCGWindowBounds as String: CGRect.zero.dictionaryRepresentation,
            ]]
        }
    }

    @Test("returns nil when no System Settings window is on screen", arguments: [
        "empty", "otherProcess", "noBounds", "zeroBounds", "wrongLayer",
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
        #expect(frames.allSatisfy { $0 == CGRect(x: 816, y: 600, width: 320, height: 200) })
    }

    @Test("repositions to the centered visible-frame fallback when System Settings closes")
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
            CGRect(x: 816, y: 600, width: 320, height: 200),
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

    @Test("accepts rectangle screens in the dependency initializer")
    func rectangleScreenDependencies() {
        let dependencies = SettingsWindowTracker.Dependencies(screens: { [self.screen] })

        #expect(dependencies.interval == .milliseconds(33))
    }

    @Test("uses the 30 Hz cadence by default")
    func defaultDependenciesUseThirtyHertzCadence() {
        let dependencies = SettingsWindowTracker.Dependencies()

        #expect(dependencies.interval == .milliseconds(33))
    }
}
