//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

enum ScanRule {
    static let forbiddenTokens = [
        "AX" + "UIElement", "AX" + "IsProcessTrusted", "CG" + "EventPost",
        "CG" + "DirectDisplay", "SC" + "Stream", "NS" + "XPCConnection",
        "URL" + "Session", "NW" + "Listener", "NW" + "Connection",
    ]

    static let promptAndPrivateTokens = [
        "CGRequest" + "ScreenCaptureAccess", "kAXTrusted" + "CheckOptionPrompt",
        "AXIsProcess" + "TrustedWithOptions", "tcc" + "util", "TCC" + ".db",
        "osa" + "script", "su" + "do",
    ]

    static func violations(in text: String) -> [String] {
        forbiddenTokens.filter { text.contains($0) }
    }

    static func promptViolations(in text: String) -> [String] {
        promptAndPrivateTokens.filter { text.contains($0) }
    }

    static func productionSources(file: String = #filePath) throws -> [(String, String)] {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources", file: file)
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources", file: file)
        return try files.map { try ($0.lastPathComponent, String(contentsOf: $0, encoding: .utf8)) }
    }
}

struct StaticScanTests {
    @Test("the shell contains no tool, observation, TCC or network token")
    func noForbiddenTokensInShell() throws {
        for (name, text) in try ScanRule.productionSources() {
            #expect(ScanRule.violations(in: text).isEmpty, "\(name)")
        }
    }

    @Test("a planted token fails the scan")
    func plantedTokenFails() {
        let planted = "let client = " + "URL" + "Session(configuration: .ephemeral)"
        let violations = ScanRule.violations(in: planted)
        #expect(violations == ["URL" + "Session"])
    }

    @Test("the update shell path schedules no timer, background task or delayed block")
    func updatePathHasNoTimer() throws {
        let paths = [
            "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/SettingsView.swift",
            "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/UpdateHelperRunner.swift",
            "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/DashboardModel.swift",
            "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/DashboardView.swift",
            "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/CopyViews.swift",
        ]
        for path in paths {
            let source = try RepoPaths.text(at: path)
            for token in ["Timer", "scheduledTask", "scheduledTimer", "asyncAfter"] {
                #expect(!source.contains(token), "\(path) contains \(token)")
            }
        }
    }

    @Test("the shell never calls a permission prompt, tccutil, osascript, sudo or TCC.db")
    func noPromptOrPrivateAPITokens() throws {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        let scanned = try files.map { file in
            let text = try String(contentsOf: file, encoding: .utf8)
            return (file.lastPathComponent, text)
        }
        let hits = scanned.filter { !ScanRule.promptViolations(in: $0.1).isEmpty }.map(\.0)
        #expect(hits.isEmpty)
    }

    @Test("a planted prompt token fails the Permissions scan")
    func plantedPromptTokenFails() {
        let planted = "CGRequest" + "ScreenCaptureAccess()"
        #expect(ScanRule.promptViolations(in: planted) == ["CGRequest" + "ScreenCaptureAccess"])
        let axPrompt = "let trusted = " + "AXIsProcess" + "TrustedWithOptions(nil)"
        #expect(ScanRule.promptViolations(in: axPrompt) == ["AXIsProcess" + "TrustedWithOptions"])
    }

    @Test("chrome ids are host-owned and the theme toggle is never a screen control")
    func chromeHostOwned() throws {
        let registry = try RegistryFixture.load()
        let chromeIDs = registry.chrome.map(\.id)
        #expect(!chromeIDs.isEmpty)
        #expect(chromeIDs.allSatisfy { $0.hasPrefix("chrome.") })
        let controlIDs = registry.screens.flatMap { $0.controls.map(\.testid) }
        #expect(controlIDs.allSatisfy { !$0.hasPrefix("chrome.") })
        #expect(!controlIDs.contains("toggle-theme"))
        let themeToggle = "chrome." + "toggle-theme"
        for (name, text) in try ScanRule.productionSources() {
            #expect(!text.contains(themeToggle), "\(name)")
        }
    }
}
