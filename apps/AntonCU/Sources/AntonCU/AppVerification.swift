//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
import OSLog

private let verificationLogger = Logger(
    subsystem: Bundle.main.bundleIdentifier ?? "io.github.mbuckaway.anton-cu",
    category: "launch-agent"
)

enum AppVerificationAction: Equatable, Sendable {
    case openPreview
    case openRoute(String)
    case openOnboarding
    case openGuide
    case showHUD
    case flashPreview
    case capture(String)
}

enum AppVerification {
    struct CaptureTarget: Equatable, Sendable {
        let windowNumber: Int
        let frame: String
    }

    static func actions(for environment: [String: String]) -> [AppVerificationAction] {
        var actions: [AppVerificationAction] = []
        if environment["ANTON_CU_UI_PREVIEW"] == "1" {
            actions.append(.openPreview)
        }
        if let route = environment["ANTON_CU_UI_ROUTE"] {
            actions.append(.openRoute(route))
        }
        if environment["ANTON_CU_UI_ONBOARDING"] == "1" {
            actions.append(.openOnboarding)
        }
        if environment["ANTON_CU_UI_GUIDE"] == "1" {
            actions.append(.openGuide)
        }
        if environment["ANTON_CU_UI_HUD"] == "1" {
            actions.append(.showHUD)
        }
        if environment["ANTON_CU_UI_FLASH_PREVIEW"] == "1" {
            actions.append(.flashPreview)
        }
        if let target = environment["ANTON_CU_CAPTURE_WINDOW"], !target.isEmpty {
            actions.append(.capture(target))
        }
        return actions
    }

    static func appearanceName(for environment: [String: String]) -> NSAppearance.Name? {
        switch environment["ANTON_CU_UI_APPEARANCE"] {
        case "light":
            .aqua
        case "dark":
            .darkAqua
        default:
            nil
        }
    }

    static func outputPath(_ path: String, index: Int, count: Int) -> String {
        guard count > 1 else { return path }
        let stem = path.hasSuffix(".png") ? String(path.dropLast(4)) : path
        return "\(stem)-\(index).png"
    }

    @MainActor
    static func captureVisibleWindows(
        to path: String,
        targets: @MainActor () -> [CaptureTarget],
        capture: @MainActor (Int, String) -> Bool,
        log: (String) -> Void
    ) {
        let windows = targets()
        guard !windows.isEmpty else {
            log("capture: no visible windows")
            return
        }
        for (index, window) in windows.enumerated() {
            let target = outputPath(path, index: index, count: windows.count)
            let status = capture(window.windowNumber, target) ? 0 : 1
            let bounds = window.frame
            let message = "capture: exit \(status) window \(window.windowNumber) bounds \(bounds)"
            log("\(message) target \(target)")
        }
    }

    /// Visible Anton-CU surface panels. Every app surface is an `NSPanel`; plain `NSWindow`s such
    /// as the menu-bar status-item windows are not capture targets.
    @MainActor
    static func visibleWindowTargets(windows: [NSWindow] = NSApp.windows) -> [CaptureTarget] {
        windows
            .filter { $0 is NSPanel && $0.isVisible && $0.windowNumber > 0 && $0.frame.width > 0 }
            .map { CaptureTarget(windowNumber: $0.windowNumber, frame: String(describing: $0.frame)) }
    }

    @MainActor
    static func captureWindow(_ windowNumber: Int, _ path: String) -> Bool {
        guard let window = NSApp.window(withWindowNumber: windowNumber) else { return false }
        return WindowCapture.write(window: window, to: path)
    }

    @MainActor
    static func captureLaunch(
        _ path: String,
        targets: @MainActor () -> [CaptureTarget] = { visibleWindowTargets() },
        capture: @MainActor (Int, String) -> Bool = captureWindow,
        log: (String) -> Void = { verificationLogger.error("\($0, privacy: .public)") }
    ) {
        captureVisibleWindows(to: path, targets: targets, capture: capture, log: log)
    }

    @MainActor
    static func run(
        _ actions: [AppVerificationAction],
        delay: Duration,
        perform: @MainActor (AppVerificationAction) async -> Void
    ) async {
        for action in actions {
            do {
                try await Task.sleep(for: delay)
            } catch {
                return
            }
            await perform(action)
        }
    }
}
