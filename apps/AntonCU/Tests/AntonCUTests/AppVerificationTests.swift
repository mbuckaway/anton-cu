//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import AppKit
import Foundation
import ShellKit
import Testing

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
            run: { _, _ in
                ran = true
                return 0
            },
            log: { logs.append($0) }
        )

        #expect(logs == ["capture: no visible windows"])
        #expect(!ran)
    }

    @Test("captures one target at the path and numbered targets for several")
    func captureTargetNaming() {
        var commands: [[String]] = []
        var logs: [String] = []
        let targets = [
            AppVerification.CaptureTarget(windowNumber: 11, frame: "frame-11"),
            AppVerification.CaptureTarget(windowNumber: 22, frame: "frame-22"),
        ]

        AppVerification.captureVisibleWindows(
            to: "/tmp/antoncu.png",
            targets: { [targets[0]] },
            run: { executable, arguments in
                commands.append([executable] + arguments)
                return 0
            },
            log: { logs.append($0) }
        )
        AppVerification.captureVisibleWindows(
            to: "/tmp/antoncu.png",
            targets: { targets },
            run: { executable, arguments in
                commands.append([executable] + arguments)
                return 3
            },
            log: { logs.append($0) }
        )

        #expect(commands[0] == ["/usr/sbin/screencapture", "-x", "-l", "11", "/tmp/antoncu.png"])
        #expect(commands[1] == ["/usr/sbin/screencapture", "-x", "-l", "11", "/tmp/antoncu.png-0.png"])
        #expect(commands[2] == ["/usr/sbin/screencapture", "-x", "-l", "22", "/tmp/antoncu.png-1.png"])
        #expect(logs.contains("capture: exit 0 window 11 bounds frame-11 target /tmp/antoncu.png"))
        #expect(logs.contains("capture: exit 3 window 22 bounds frame-22 target /tmp/antoncu.png-1.png"))
    }

    @Test("filters hidden and zero-size windows out of the capture targets")
    func visibleWindowTargetsFilter() {
        _ = NSApplication.shared
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.orderFrontRegardless()
        defer { window.orderOut(nil) }

        let targets = AppVerification.visibleWindowTargets(windows: [window])

        #expect(targets.count == 1)
        #expect(targets.first?.windowNumber == window.windowNumber)
        #expect(targets.first?.frame == String(describing: window.frame))
    }

    @Test("launches capture through the injected targets and logger")
    @MainActor
    func captureLaunchUsesInjectedDependencies() {
        var logs: [String] = []

        AppVerification.captureLaunch(
            "/tmp/antoncu.png",
            targets: { [AppVerification.CaptureTarget(windowNumber: 7, frame: "frame-7")] },
            run: { _, _ in 0 },
            log: { logs.append($0) }
        )

        #expect(logs == ["capture: exit 0 window 7 bounds frame-7 target /tmp/antoncu.png"])
    }

    @Test("maps the screencapture process exit status and launch failure")
    func screencaptureProcessStatus() {
        #expect(AppVerification.runScreencapture("/usr/bin/true", []) == 0)
        #expect(AppVerification.runScreencapture("/nonexistent/antoncu-capture", []) == -1)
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

private final class BundleToken: NSObject {}
