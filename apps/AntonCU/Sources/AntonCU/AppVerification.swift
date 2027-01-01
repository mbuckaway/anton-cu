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

    static func captureVisibleWindows(
        to path: String,
        targets: () -> [CaptureTarget],
        run: (String, [String]) -> Int32,
        log: (String) -> Void
    ) {
        let windows = targets()
        guard !windows.isEmpty else {
            log("capture: no visible windows")
            return
        }
        for (index, window) in windows.enumerated() {
            let target = windows.count == 1 ? path : "\(path)-\(index).png"
            let status = run(
                "/usr/sbin/screencapture",
                ["-x", "-l", "\(window.windowNumber)", target]
            )
            let bounds = window.frame
            let message = "capture: exit \(status) window \(window.windowNumber) bounds \(bounds)"
            log("\(message) target \(target)")
        }
    }

    @MainActor
    static func visibleWindowTargets(windows: [NSWindow] = NSApp.windows) -> [CaptureTarget] {
        windows
            .filter { $0.isVisible && $0.windowNumber > 0 && $0.frame.width > 0 }
            .map { CaptureTarget(windowNumber: $0.windowNumber, frame: String(describing: $0.frame)) }
    }

    static func runScreencapture(_ executable: String, _ arguments: [String]) -> Int32 {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments
        do {
            try process.run()
            process.waitUntilExit()
            return process.terminationStatus
        } catch {
            let message = "capture failed: \(error.localizedDescription)"
            verificationLogger.error("\(message, privacy: .public)")
            return -1
        }
    }

    @MainActor
    static func captureLaunch(
        _ path: String,
        targets: @MainActor () -> [CaptureTarget] = { visibleWindowTargets() },
        run: (String, [String]) -> Int32 = runScreencapture,
        log: (String) -> Void = { verificationLogger.error("\($0, privacy: .public)") }
    ) {
        captureVisibleWindows(to: path, targets: targets, run: run, log: log)
    }
}
