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

    static func violations(in text: String) -> [String] {
        forbiddenTokens.filter { text.contains($0) }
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
