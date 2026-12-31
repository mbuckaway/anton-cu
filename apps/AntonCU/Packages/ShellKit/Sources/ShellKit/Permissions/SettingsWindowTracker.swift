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

    /// Match a window whose owner process is System Settings and read only its bounds.
    ///
    /// Window titles are never read: the title is nil without the Screen Recording grant while
    /// owner and bounds are always returned (spike 28).
    static func bounds(
        in windows: [[String: Any]],
        bundleIdentifier: (pid_t) -> String?
    ) -> CGRect? {
        for window in windows {
            guard let pidNumber = window[kCGWindowOwnerPID as String] as? NSNumber,
                  let pid = pid_t(exactly: pidNumber.int32Value),
                  bundleIdentifier(pid) == Self.bundleIdentifier,
                  let boundsDictionary = window[kCGWindowBounds as String] as? NSDictionary,
                  let bounds = CGRect(dictionaryRepresentation: boundsDictionary),
                  bounds.width > 0, bounds.height > 0
            else { continue }
            return bounds
        }
        return nil
    }
}

enum SettingsWindowDock {
    static let gap: CGFloat = 16

    static func screenContaining(_ rect: CGRect, in screens: [CGRect]) -> CGRect? {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        return screens.first { $0.contains(center) }
    }

    /// Pure docking math in Core Graphics coordinates (top-left origin).
    ///
    /// The result is an AppKit screen frame (bottom-left origin). The panel centers under the
    /// Settings window with a 16 pt gap, clamps to the screen edges, and centers on the main
    /// screen when Settings is missing.
    static func computeDock(
        settingsCG: CGRect?,
        panelSize: CGSize,
        screens: [CGRect],
        flipHeight: CGFloat,
        gap: CGFloat = gap
    ) -> CGRect {
        let main = screens.first ?? CGRect(origin: .zero, size: panelSize)
        let screen = settingsCG.flatMap { screenContaining($0, in: screens) } ?? main
        let originCG = dockOrigin(settingsCG: settingsCG, panelSize: panelSize, screen: screen, gap: gap)
        let x = clamp(originCG.x, lower: screen.minX, upper: screen.maxX - panelSize.width)
        let y = clamp(originCG.y, lower: screen.minY, upper: screen.maxY - panelSize.height)
        return CGRect(
            x: x,
            y: flipHeight - (y + panelSize.height),
            width: panelSize.width,
            height: panelSize.height
        )
    }

    private static func dockOrigin(
        settingsCG: CGRect?, panelSize: CGSize, screen: CGRect, gap: CGFloat
    ) -> CGPoint {
        if let settingsCG {
            return CGPoint(
                x: settingsCG.midX - panelSize.width / 2,
                y: settingsCG.maxY + gap
            )
        }
        return CGPoint(
            x: screen.midX - panelSize.width / 2,
            y: screen.midY - panelSize.height / 2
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
        var screens: @MainActor () -> [CGRect] = SettingsWindowTracker.screenFramesCG
        var flipHeight: @MainActor () -> CGFloat = SettingsWindowTracker.primaryScreenHeight
        var sleep: @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) }
        var runTask: @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
            Task { await body() }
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

    static func screenFramesCG() -> [CGRect] {
        let flipHeight = primaryScreenHeight()
        return NSScreen.screens.map { screen in
            let frame = screen.frame
            return CGRect(
                x: frame.minX,
                y: flipHeight - frame.maxY,
                width: frame.width,
                height: frame.height
            )
        }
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

    func poll() {
        guard isTracking, let panelSizeProvider, let reposition else { return }
        let settingsCG = SystemSettingsWindow.bounds(
            in: dependencies.windows(),
            bundleIdentifier: dependencies.bundleIdentifier
        )
        let frame = SettingsWindowDock.computeDock(
            settingsCG: settingsCG,
            panelSize: panelSizeProvider(),
            screens: dependencies.screens(),
            flipHeight: dependencies.flipHeight()
        )
        reposition(frame)
    }
}
