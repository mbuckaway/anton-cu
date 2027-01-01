//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import Foundation

enum SystemSettingsWindow {
    static let bundleIdentifier = "com.apple.systempreferences"

    static func currentWindows() -> [[String: Any]] {
        let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
        return (CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]]) ?? []
    }

    static func runningBundleIdentifier(pid: pid_t) -> String? {
        NSRunningApplication(processIdentifier: pid)?.bundleIdentifier
    }

    /// Match the largest layer-0 window owned by System Settings and read only its bounds.
    ///
    /// Window titles are never read: the title is nil without the Screen Recording grant while
    /// owner and bounds are always returned (spike 28).
    static func bounds(
        in windows: [[String: Any]],
        bundleIdentifier: (pid_t) -> String?
    ) -> CGRect? {
        var largest: CGRect?
        for window in windows {
            guard let pidNumber = window[kCGWindowOwnerPID as String] as? NSNumber,
                  let pid = pid_t(exactly: pidNumber.int32Value),
                  bundleIdentifier(pid) == Self.bundleIdentifier,
                  let layer = window[kCGWindowLayer as String] as? NSNumber,
                  layer.intValue == 0,
                  let boundsDictionary = window[kCGWindowBounds as String] as? NSDictionary,
                  let bounds = CGRect(dictionaryRepresentation: boundsDictionary),
                  bounds.width > 0, bounds.height > 0
            else { continue }
            if largest == nil || bounds.width * bounds.height > largestArea(largest) {
                largest = bounds
            }
        }
        return largest
    }

    private static func largestArea(_ rect: CGRect?) -> CGFloat {
        guard let rect else { return 0 }
        return rect.width * rect.height
    }
}

struct SettingsScreenGeometry: Equatable, Sendable {
    let frame: CGRect
    let visibleFrame: CGRect
}

enum SettingsDockSide: Equatable, Sendable {
    case left, right
}

enum SettingsWindowDock {
    static let gap: CGFloat = 16

    static func screenContaining(
        _ rect: CGRect, in screens: [SettingsScreenGeometry]
    ) -> SettingsScreenGeometry? {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        if let containing = screens.first(where: { $0.frame.contains(center) }) {
            return containing
        }
        var best: SettingsScreenGeometry?
        var bestArea: CGFloat = 0
        for screen in screens {
            let intersection = screen.frame.intersection(rect)
            guard !intersection.isNull, intersection.width > 0, intersection.height > 0 else { continue }
            let area = intersection.width * intersection.height
            if area > bestArea {
                best = screen
                bestArea = area
            }
        }
        return best
    }

    static func screenContaining(_ rect: CGRect, in screens: [CGRect]) -> CGRect? {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        return screens.first { $0.contains(center) }
    }

    static func dockSide(
        settingsCG: CGRect,
        panelWidth: CGFloat,
        visibleFrame: CGRect,
        gap: CGFloat = gap
    ) -> SettingsDockSide {
        let rightRoom = visibleFrame.maxX - settingsCG.maxX - gap - panelWidth
        let leftRoom = settingsCG.minX - visibleFrame.minX - gap - panelWidth
        return rightRoom >= leftRoom ? .right : .left
    }

    /// Pure docking math in Core Graphics coordinates (top-left origin).
    ///
    /// The result is an AppKit screen frame (bottom-left origin). The panel docks to the side of
    /// the Settings window with more room inside the screen visible frame, top-aligned with that
    /// window, 16 pt away, and clamped inside the visible frame. When Settings is missing the
    /// panel centres in the main screen's visible frame.
    static func computeDock(
        settingsCG: CGRect?,
        panelSize: CGSize,
        screens: [SettingsScreenGeometry],
        flipHeight: CGFloat,
        gap: CGFloat = gap
    ) -> CGRect {
        let main = screens.first { $0.frame.origin == .zero } ?? screens.first
        let fallbackVisible = main?.visibleFrame ?? CGRect(origin: .zero, size: panelSize)
        let screen: SettingsScreenGeometry?
        if let settingsCG {
            screen = screenContaining(settingsCG, in: screens)
        } else {
            screen = nil
        }
        let visible: CGRect
        let originCG: CGPoint
        if let settingsCG, let screen {
            visible = screen.visibleFrame
            let side = dockSide(
                settingsCG: settingsCG, panelWidth: panelSize.width, visibleFrame: visible, gap: gap
            )
            let proposedX = side == .right
                ? settingsCG.maxX + gap
                : settingsCG.minX - gap - panelSize.width
            originCG = CGPoint(x: proposedX, y: settingsCG.minY)
        } else {
            visible = fallbackVisible
            originCG = CGPoint(
                x: visible.midX - panelSize.width / 2,
                y: visible.midY - panelSize.height / 2
            )
        }
        let x = clamp(originCG.x, lower: visible.minX, upper: visible.maxX - panelSize.width)
        let y = clamp(originCG.y, lower: visible.minY, upper: visible.maxY - panelSize.height)
        return CGRect(
            x: x,
            y: flipHeight - (y + panelSize.height),
            width: panelSize.width,
            height: panelSize.height
        )
    }

    static func computeDock(
        settingsCG: CGRect?,
        panelSize: CGSize,
        screens: [CGRect],
        flipHeight: CGFloat,
        gap: CGFloat = gap
    ) -> CGRect {
        let geometry = screens.map { SettingsScreenGeometry(frame: $0, visibleFrame: $0) }
        return computeDock(
            settingsCG: settingsCG, panelSize: panelSize, screens: geometry,
            flipHeight: flipHeight, gap: gap
        )
    }

    private static func clamp(_ value: CGFloat, lower: CGFloat, upper: CGFloat) -> CGFloat {
        let boundedUpper = Swift.max(lower, upper)
        return Swift.min(Swift.max(value, lower), boundedUpper)
    }
}

@MainActor
final class SettingsWindowTracker {
    struct Dependencies {
        var interval: Duration = .milliseconds(33)
        var windows: () -> [[String: Any]] = SystemSettingsWindow.currentWindows
        var bundleIdentifier: (pid_t) -> String? = SystemSettingsWindow.runningBundleIdentifier
        var screens: @MainActor () -> [SettingsScreenGeometry] = SettingsWindowTracker.screenGeometryCG
        var flipHeight: @MainActor () -> CGFloat = SettingsWindowTracker.primaryScreenHeight
        var sleep: @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) }
        var runTask: @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
            Task { await body() }
        }

        init(
            interval: Duration = .milliseconds(33),
            windows: @escaping () -> [[String: Any]] = SystemSettingsWindow.currentWindows,
            bundleIdentifier: @escaping (pid_t) -> String? = SystemSettingsWindow.runningBundleIdentifier,
            screens: @escaping @MainActor () -> [SettingsScreenGeometry] = SettingsWindowTracker.screenGeometryCG,
            flipHeight: @escaping @MainActor () -> CGFloat = SettingsWindowTracker.primaryScreenHeight,
            sleep: @escaping @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) },
            runTask: @escaping @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
                Task { await body() }
            }
        ) {
            self.interval = interval
            self.windows = windows
            self.bundleIdentifier = bundleIdentifier
            self.screens = screens
            self.flipHeight = flipHeight
            self.sleep = sleep
            self.runTask = runTask
        }

        init(
            interval: Duration = .milliseconds(33),
            windows: @escaping () -> [[String: Any]] = SystemSettingsWindow.currentWindows,
            bundleIdentifier: @escaping (pid_t) -> String? = SystemSettingsWindow.runningBundleIdentifier,
            screens: @escaping @MainActor () -> [CGRect],
            flipHeight: @escaping @MainActor () -> CGFloat = SettingsWindowTracker.primaryScreenHeight,
            sleep: @escaping @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) },
            runTask: @escaping @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
                Task { await body() }
            }
        ) {
            self.init(
                interval: interval, windows: windows, bundleIdentifier: bundleIdentifier,
                screens: { screens().map { SettingsScreenGeometry(frame: $0, visibleFrame: $0) } },
                flipHeight: flipHeight, sleep: sleep, runTask: runTask
            )
        }
    }

    private let dependencies: Dependencies
    private var task: Task<Void, Never>?
    private var panelSizeProvider: (() -> CGSize)?
    private var reposition: ((CGRect) -> Void)?
    private(set) var isTracking = false

    init(dependencies: Dependencies = Dependencies()) {
        self.dependencies = dependencies
    }

    static func primaryScreenHeight() -> CGFloat {
        NSScreen.screens.first?.frame.height ?? 0
    }

    static func screenGeometryCG() -> [SettingsScreenGeometry] {
        let flipHeight = primaryScreenHeight()
        return NSScreen.screens.map { screen in
            SettingsScreenGeometry(
                frame: flip(screen.frame, flipHeight: flipHeight),
                visibleFrame: flip(screen.visibleFrame, flipHeight: flipHeight)
            )
        }
    }

    static func screenFramesCG() -> [CGRect] {
        screenGeometryCG().map(\.frame)
    }

    private static func flip(_ frame: CGRect, flipHeight: CGFloat) -> CGRect {
        CGRect(
            x: frame.minX,
            y: flipHeight - frame.maxY,
            width: frame.width,
            height: frame.height
        )
    }

    func start(panelSize: @escaping () -> CGSize, reposition: @escaping (CGRect) -> Void) {
        stop()
        panelSizeProvider = panelSize
        self.reposition = reposition
        isTracking = true
        poll()
        task = dependencies.runTask { [weak self] in
            while !Task.isCancelled {
                guard let current = self, current.isTracking else { return }
                current.poll()
                guard let sleeper = self, sleeper.isTracking else { return }
                do {
                    try await sleeper.dependencies.sleep(sleeper.dependencies.interval)
                } catch {
                    return
                }
            }
        }
    }

    func stop() {
        isTracking = false
        task?.cancel()
        task = nil
        panelSizeProvider = nil
        reposition = nil
    }

    func dockFrame(panelSize: CGSize) -> CGRect {
        let settingsCG = SystemSettingsWindow.bounds(
            in: dependencies.windows(),
            bundleIdentifier: dependencies.bundleIdentifier
        )
        return SettingsWindowDock.computeDock(
            settingsCG: settingsCG,
            panelSize: panelSize,
            screens: dependencies.screens(),
            flipHeight: dependencies.flipHeight()
        )
    }

    func poll() {
        guard isTracking, let panelSizeProvider, let reposition else { return }
        reposition(dockFrame(panelSize: panelSizeProvider()))
    }
}
