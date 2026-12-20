//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct RouteSnapshotTests {
    @Test("snapshot 01-panel-dashboard")
    func snapshot01PanelDashboard() throws {
        try SnapshotWalker.assertSnapshot(.dashboard)
    }

    @Test("snapshot 02-computer-apps")
    func snapshot02ComputerApps() throws {
        try SnapshotWalker.assertSnapshot(.computerApps)
    }

    @Test("snapshot 03-permissions-onboarding")
    func snapshot03PermissionsOnboarding() throws {
        try SnapshotWalker.assertSnapshot(.permissionsOnboarding)
    }

    @Test("snapshot 04-browser-bridge")
    func snapshot04BrowserBridge() throws {
        try SnapshotWalker.assertSnapshot(.browserBridge)
    }

    @Test("snapshot 05-agent-connections")
    func snapshot05AgentConnections() throws {
        try SnapshotWalker.assertSnapshot(.agentConnections)
    }

    @Test("snapshot 06-recording-hud")
    func snapshot06RecordingHud() throws {
        try SnapshotWalker.assertSnapshot(.recordingHud)
    }

    @Test("snapshot 07-operation-preview")
    func snapshot07OperationPreview() throws {
        try SnapshotWalker.assertSnapshot(.operationPreview)
    }

    @Test("snapshot 08-settings-updates")
    func snapshot08SettingsUpdates() throws {
        try SnapshotWalker.assertSnapshot(.settingsUpdates)
    }

    @Test("snapshot 09-security-local-only")
    func snapshot09SecurityLocalOnly() throws {
        try SnapshotWalker.assertSnapshot(.securityLocalOnly)
    }

    @Test("walks and scrolls the four overflowing routes into view")
    func scrollingWalksOverflowingRoutes() {
        let overflowing = Route.allCases.filter(\.overflows)
        #expect(overflowing.map(\.slug) == [
            "01-panel-dashboard", "04-browser-bridge", "05-agent-connections", "09-security-local-only",
        ])
        for route in overflowing {
            let lines = SnapshotWalker.lines(
                for: route, controls: RouteControls.controls(for: route)
            )
            #expect(!lines.isEmpty)
            for line in lines {
                let parts = line.split(separator: "|")
                #expect(parts.count == 3)
                let rect = parts[2].split(separator: ",").compactMap { Int($0) }
                #expect(rect.count == 4)
                #expect(rect[1] >= 0)
                #expect(rect[1] + rect[3] <= Int(route.height))
            }
        }
    }
}
