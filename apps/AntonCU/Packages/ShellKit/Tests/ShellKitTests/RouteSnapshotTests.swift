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

    @Test("walks and scrolls the four overflowing routes within the frozen fixture size")
    func scrollingWalksOverflowingRoutes() throws {
        let overflowing = Route.allCases.filter(\.overflows)
        #expect(overflowing.map(\.slug) == [
            "01-panel-dashboard", "04-browser-bridge", "05-agent-connections", "09-security-local-only",
        ])
        for route in overflowing {
            let nodes = try SnapshotWalker.nodes(for: route)
            #expect(!nodes.isEmpty)
            for node in nodes {
                #expect(node.x >= 0 && node.y >= 0)
                #expect(node.x + node.width <= Int(route.width))
                #expect(node.y + node.height <= Int(route.height))
            }
        }
    }

    @Test("the walker fails when an identifier is removed or corrupted")
    func negativeMissingIdentifier() throws {
        let route = Route.dashboard
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        let roles = Dictionary(uniqueKeysWithValues: screen.controls.map { ($0.a11y, $0.role) })
        let golden = try String(contentsOf: SnapshotWalker.goldenURL(for: route), encoding: .utf8)
        let corrupted = controls.map { control in
            control.testID == "security-line"
                ? ControlSpec(
                    route: route, testID: "removed", role: control.role, kind: control.kind,
                    copyKey: control.copyKey
                )
                : control
        }
        let lines = SnapshotWalker.fallbackNodes(route: route, controls: corrupted, roles: roles).map(\.line)
        let text = lines.joined(separator: "\n") + "\n"
        #expect(!lines.contains { $0.hasPrefix("anton-cu.panel-dashboard.security-line|") })
        #expect(text != golden)
    }
}
