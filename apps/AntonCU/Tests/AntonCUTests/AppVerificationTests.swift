//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import AppKit
import Foundation
import ShellKit
import Testing

private enum VerificationRepo {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        while url.path != "/" {
            let marker = "docs/ui-control-registry.json"
            if FileManager.default.fileExists(atPath: url.appendingPathComponent(marker).path) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func text(_ relativePath: String, file: String = #filePath) throws -> String {
        try String(contentsOf: root(file: file).appendingPathComponent(relativePath), encoding: .utf8)
    }
}

private func actionLabel(_ action: AppVerificationAction) -> String {
    switch action {
    case .openPreview: "openPreview"
    case let .openRoute(route): "openRoute:\(route)"
    case .openOnboarding: "openOnboarding"
    case .openGuide: "openGuide"
    case .showHUD: "showHUD"
    case .flashPreview: "flashPreview"
    case let .capture(path): "capture:\(path)"
    }
}

@MainActor
struct AppVerificationTests {
    @Test("maps every verification environment flag to an ordered action list")
    func mapsEnvironmentFlags() {
        let environment = [
            "ANTON_CU_UI_PREVIEW": "1",
            "ANTON_CU_UI_ROUTE": "09-security-local-only",
            "ANTON_CU_UI_ONBOARDING": "1",
            "ANTON_CU_UI_GUIDE": "1",
            "ANTON_CU_UI_HUD": "1",
            "ANTON_CU_UI_FLASH_PREVIEW": "1",
            "ANTON_CU_CAPTURE_WINDOW": "/tmp/antoncu.png",
        ]

        let actions = AppVerification.actions(for: environment)

        #expect(actions == [
            .openPreview, .openRoute("09-security-local-only"), .openOnboarding,
            .openGuide, .showHUD, .flashPreview, .capture("/tmp/antoncu.png"),
        ])
    }

    @Test("ignores disabled flags and an empty capture path")
    func ignoresDisabledFlags() {
        let environment = [
            "ANTON_CU_UI_PREVIEW": "0",
            "ANTON_CU_UI_ONBOARDING": "yes",
            "ANTON_CU_CAPTURE_WINDOW": "",
        ]

        #expect(AppVerification.actions(for: environment).isEmpty)
        #expect(AppVerification.actions(for: [:]).isEmpty)
    }

    @Test("reports when no visible window is available for capture")
    func captureWithoutWindowsLogs() {
        var logs: [String] = []
        var ran = false

        AppVerification.captureVisibleWindows(
            to: "/tmp/antoncu.png",
            targets: { [] },
            capture: { _, _ in
                ran = true
                return true
            },
            log: { logs.append($0) }
        )

        #expect(logs == ["capture: no visible windows"])
        #expect(!ran)
    }

    @Test("names single-target output as given and multi-target output with the png stem and index")
    func outputPathNaming() {
        #expect(AppVerification.outputPath("/tmp/a.png", index: 0, count: 1) == "/tmp/a.png")
        #expect(AppVerification.outputPath("/tmp/a", index: 0, count: 1) == "/tmp/a")
        #expect(AppVerification.outputPath("/tmp/a.png", index: 0, count: 2) == "/tmp/a-0.png")
        #expect(AppVerification.outputPath("/tmp/a.png", index: 1, count: 2) == "/tmp/a-1.png")
        #expect(AppVerification.outputPath("/tmp/a", index: 0, count: 2) == "/tmp/a-0.png")
        #expect(AppVerification.outputPath("/tmp/a", index: 2, count: 3) == "/tmp/a-2.png")
    }

    @Test("captures each target through the injected closure and logs its status")
    func captureTargetNaming() {
        var captures: [String] = []
        var logs: [String] = []
        let targets = [
            AppVerification.CaptureTarget(windowNumber: 11, frame: "frame-11"),
            AppVerification.CaptureTarget(windowNumber: 22, frame: "frame-22"),
        ]

        AppVerification.captureVisibleWindows(
            to: "/tmp/antoncu.png",
            targets: { [targets[0]] },
            capture: { number, path in
                captures.append("\(number) \(path)")
                return true
            },
            log: { logs.append($0) }
        )
        AppVerification.captureVisibleWindows(
            to: "/tmp/antoncu.png",
            targets: { targets },
            capture: { number, path in
                captures.append("\(number) \(path)")
                return number == 11
            },
            log: { logs.append($0) }
        )

        #expect(captures == [
            "11 /tmp/antoncu.png",
            "11 /tmp/antoncu-0.png",
            "22 /tmp/antoncu-1.png",
        ])
        #expect(logs == [
            "capture: exit 0 window 11 bounds frame-11 target /tmp/antoncu.png",
            "capture: exit 0 window 11 bounds frame-11 target /tmp/antoncu-0.png",
            "capture: exit 1 window 22 bounds frame-22 target /tmp/antoncu-1.png",
        ])
    }

    @Test("filters to visible surface panels and excludes plain windows")
    func visibleWindowTargetsFilter() {
        _ = NSApplication.shared
        let panel = NSPanel(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        let plain = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 36, height: 30),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        panel.orderFrontRegardless()
        plain.orderFrontRegardless()
        defer {
            panel.orderOut(nil)
            plain.orderOut(nil)
        }

        let targets = AppVerification.visibleWindowTargets(windows: [panel, plain])

        #expect(targets.count == 1)
        #expect(targets.first?.windowNumber == panel.windowNumber)
        #expect(targets.first?.frame == String(describing: panel.frame))
    }

    @Test("launches capture through the injected targets, capturer and logger")
    func captureLaunchUsesInjectedDependencies() {
        var logs: [String] = []

        AppVerification.captureLaunch(
            "/tmp/antoncu.png",
            targets: { [AppVerification.CaptureTarget(windowNumber: 7, frame: "frame-7")] },
            capture: { number, path in number == 7 && path == "/tmp/antoncu.png" },
            log: { logs.append($0) }
        )

        #expect(logs == ["capture: exit 0 window 7 bounds frame-7 target /tmp/antoncu.png"])
    }

    @Test("resolves the default capture closure by window number")
    func captureWindowResolvesWindowNumber() {
        _ = NSApplication.shared

        #expect(!AppVerification.captureWindow(-1, "/tmp/antoncu-missing.png"))
    }

    @Test("forwards every verification action to its host surface")
    func performRoutesActions() async {
        let delegate = AppDelegate()

        await delegate.perform(.openPreview)
        await delegate.perform(.openRoute("not-a-route"))
        await delegate.perform(.openOnboarding)
        await delegate.perform(.openGuide)
        await delegate.perform(.showHUD)
        await delegate.perform(.flashPreview)
        delegate.applyVerificationHooks(
            environment: ["ANTON_CU_UI_ROUTE": "not-a-route"], delay: .zero
        )
        for _ in 0 ..< 50 where delegate.launchAgentStatus != nil {
            await Task.yield()
        }
        await Task.yield()

        #expect(delegate.launchAgentStatus == nil)
    }

    @Test("resolves the app resource bundle and falls back to the supplied main bundle")
    func resourceBundleResolution() throws {
        let testBundle = Bundle(for: BundleToken.self)
        let hostBundle = try #require(Bundle(path: "/tmp"))
        let fallback = AntonCUResources.resolve(main: testBundle, host: hostBundle)
        let direct = AntonCUResources.bundle

        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("antoncu-resources-\(UUID().uuidString)", isDirectory: true)
        let resourceBundle = root.appendingPathComponent("AntonCU_AntonCU.bundle", isDirectory: true)
        let contents = resourceBundle.appendingPathComponent("Contents", isDirectory: true)
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        try """
        <?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.resource</string></dict></plist>
        """.write(to: contents.appendingPathComponent("Info.plist"), atomically: true, encoding: .utf8)
        let host = try #require(Bundle(path: root.path))
        let resolved = AntonCUResources.resolve(main: testBundle, host: host)

        #expect(resolved.bundleURL.standardizedFileURL.path == resourceBundle.standardizedFileURL.path)
        #expect(fallback.bundlePath == testBundle.bundlePath)
        #expect(!direct.bundlePath.isEmpty)
    }
}

@MainActor
struct AppVerificationHookTests {
    @Test("maps the appearance hook to aqua and dark aqua and ignores invalid values")
    func appearanceMapping() {
        #expect(AppVerification.appearanceName(for: ["ANTON_CU_UI_APPEARANCE": "light"]) == .aqua)
        #expect(AppVerification.appearanceName(for: ["ANTON_CU_UI_APPEARANCE": "dark"]) == .darkAqua)
        #expect(AppVerification.appearanceName(for: ["ANTON_CU_UI_APPEARANCE": "sepia"]) == nil)
        #expect(AppVerification.appearanceName(for: ["ANTON_CU_UI_APPEARANCE": "Dark"]) == nil)
        #expect(AppVerification.appearanceName(for: [:]) == nil)
    }

    @Test("applies the requested appearance synchronously when hooks run")
    func hooksApplyAppearanceSynchronously() {
        _ = NSApplication.shared
        let delegate = AppDelegate()
        defer { NSApplication.shared.appearance = nil }

        NSApplication.shared.appearance = NSAppearance(named: .aqua)
        delegate.applyVerificationHooks(
            environment: ["ANTON_CU_UI_APPEARANCE": "dark"],
            delay: .seconds(5)
        )
        #expect(NSApplication.shared.appearance?.name == .darkAqua)

        NSApplication.shared.appearance = NSAppearance(named: .aqua)
        delegate.applyVerificationHooks(
            environment: ["ANTON_CU_UI_APPEARANCE": "unknown"],
            delay: .seconds(5)
        )
        #expect(NSApplication.shared.appearance?.name == .aqua)
    }

    @Test("runs verification actions sequentially in one task so each sees the prior state")
    func actionsRunSequentially() async {
        var seen: [String] = []
        var prior: [[String]] = []

        await AppVerification.run(
            [.openPreview, .openRoute("route"), .capture("/tmp/antoncu.png")],
            delay: .zero
        ) { action in
            prior.append(seen)
            seen.append(actionLabel(action))
        }

        #expect(prior == [[], ["openPreview"], ["openPreview", "openRoute:route"]])
        #expect(seen == ["openPreview", "openRoute:route", "capture:/tmp/antoncu.png"])
    }

    @Test("stops the verification action sequence when cancelled")
    func cancelledSequenceStops() async {
        var seen: [String] = []

        let task = Task { @MainActor in
            await AppVerification.run([.openPreview, .showHUD], delay: .seconds(5)) { action in
                seen.append(actionLabel(action))
            }
        }
        task.cancel()
        await task.value

        #expect(seen.isEmpty)
    }

    @Test("captures without launching a subprocess")
    func noSubprocessCapture() throws {
        let verification = try VerificationRepo.text(
            "apps/AntonCU/Sources/AntonCU/AppVerification.swift"
        )
        let capture = try VerificationRepo.text(
            "apps/AntonCU/Sources/AntonCU/WindowCapture.swift"
        )

        #expect(!verification.contains("Process"))
        #expect(!capture.contains("Process"))
        #expect(!verification.contains("screencapture"))
        #expect(!capture.contains("screencapture"))
    }
}

private final class BundleToken: NSObject {}
