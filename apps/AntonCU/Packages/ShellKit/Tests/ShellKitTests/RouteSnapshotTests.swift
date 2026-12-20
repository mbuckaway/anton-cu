//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct RouteSnapshotTests {
    private func routeInputs(_ route: Route) throws -> (
        controls: [ControlSpec], roles: [String: String]
    ) {
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        let roles = Dictionary(uniqueKeysWithValues: screen.controls.map { ($0.a11y, $0.role) })
        return (controls, roles)
    }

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
        let (controls, roles) = try routeInputs(route)
        let golden = try String(contentsOf: SnapshotWalker.goldenURL(for: route), encoding: .utf8)
        let removed = controls.filter { $0.testID != "security-line" }
        let lines = try SnapshotWalker.measuredNodes(route: route, controls: removed, roles: roles)
            .map(\.goldenLine)
        let text = lines.joined(separator: "\n") + "\n"
        #expect(!lines.contains { $0.hasPrefix("anton-cu.panel-dashboard.security-line|") })
        #expect(text != golden)
        let corrupted = controls.map { control in
            control.testID == "security-line"
                ? ControlSpec(
                    route: route, testID: "removed", role: control.role, kind: control.kind,
                    copyKey: control.copyKey
                )
                : control
        }
        #expect(throws: SnapshotError.missingRegistryRole(route.identifier("removed"))) {
            try SnapshotWalker.measuredNodes(route: route, controls: corrupted, roles: roles)
        }
    }

    @Test("golden roles come from the registry even when the model role is altered")
    func roleFromRegistry() throws {
        let route = Route.securityLocalOnly
        let (controls, roles) = try routeInputs(route)
        let altered = controls.map { control in
            ControlSpec(
                route: control.route, testID: control.testID, role: "tampered-role", kind: control.kind,
                copyKey: control.copyKey, valueKey: control.valueKey, valueVariant: control.valueVariant,
                valueText: control.valueText, isEnabled: control.isEnabled, isVisible: control.isVisible,
                isOn: control.isOn
            )
        }
        let nodes = try SnapshotWalker.measuredNodes(route: route, controls: altered, roles: roles)
        #expect(nodes.allSatisfy { node in roles[node.identifier] == node.role })
        #expect(nodes.allSatisfy { $0.role != "tampered-role" })
        let lines = nodes.map(\.goldenLine)
        let actual = lines.joined(separator: "\n") + "\n"
        let golden = try String(contentsOf: SnapshotWalker.goldenURL(for: route), encoding: .utf8)
        #expect(actual == golden)
        #expect(lines.allSatisfy { line in
            let parts = line.split(separator: "|", maxSplits: 1).map(String.init)
            return parts.count == 2 && roles[parts[0]] == parts[1]
        })
    }

    @Test("the walker fails when the registry has no role for a control")
    func missingRegistryRoleFails() throws {
        let route = Route.securityLocalOnly
        let (controls, roles) = try routeInputs(route)
        let missingID = try #require(controls.first?.a11y)
        var incomplete = roles
        incomplete.removeValue(forKey: missingID)
        #expect(throws: SnapshotError.missingRegistryRole(missingID)) {
            try SnapshotWalker.measuredNodes(route: route, controls: controls, roles: incomplete)
        }
    }

    @Test("layout fails when a visible control has no measured height")
    func missingMeasuredHeightFails() throws {
        let route = Route.securityLocalOnly
        let (controls, roles) = try routeInputs(route)
        let missingID = try #require(controls.first?.a11y)
        var heights = Dictionary(uniqueKeysWithValues: controls.map { ($0.a11y, 20) })
        heights.removeValue(forKey: missingID)
        #expect(throws: SnapshotError.missingMeasuredHeight(missingID)) {
            try SnapshotWalker.layoutNodes(route: route, controls: controls, roles: roles, heights: heights)
        }
    }

    @Test("changing measured heights shifts later frames and changes layout output")
    func heightChangeShiftsLaterFrames() throws {
        let route = Route.computerApps
        let (controls, roles) = try routeInputs(route)
        let firstID = try #require(controls.first?.a11y)
        let baselineHeights = Dictionary(uniqueKeysWithValues: controls.map { ($0.a11y, 20) })
        let baseline = try SnapshotWalker.layoutNodes(
            route: route, controls: controls, roles: roles, heights: baselineHeights
        )
        var tallerHeights = baselineHeights
        tallerHeights[firstID] = 60
        let changed = try SnapshotWalker.layoutNodes(
            route: route, controls: controls, roles: roles, heights: tallerHeights
        )
        #expect(baseline.nodes.first?.y == 12)
        #expect(changed.nodes.first?.y == 12)
        #expect(baseline.nodes[1].y == 40)
        #expect(changed.nodes[1].y == 80)
        #expect(changed.nodes.map(\.frameLine) != baseline.nodes.map(\.frameLine))
        #expect(changed.contentHeight == baseline.contentHeight + 40)
        let measured = try SnapshotWalker.measuredNodes(
            route: route, controls: controls, roles: roles
        ) { control in
            control.a11y == firstID ? 60 : 20
        }
        #expect(measured == changed.nodes)
    }

    @Test(
        "a non-overflow route rejects measured heights that exceed the frozen height",
        arguments: [Route.computerApps, .permissionsOnboarding, .operationPreview, .settingsUpdates]
    )
    func nonOverflowRouteRejectsExcessiveHeights(route: Route) throws {
        let (controls, roles) = try routeInputs(route)
        let heights = Dictionary(uniqueKeysWithValues: controls.map { ($0.a11y, 900) })
        let contentHeight = 12 + controls.count * 900 + (controls.count - 1) * 8 + 12
        #expect(throws: SnapshotError.contentExceedsRouteHeight(
            route: route.slug, contentHeight: contentHeight, routeHeight: Int(route.height.rounded())
        )) {
            try SnapshotWalker.layoutNodes(route: route, controls: controls, roles: roles, heights: heights)
        }
    }

    @Test(
        "overflow and compact HUD routes clamp excessive heights within the frozen bounds",
        arguments: [Route.dashboard, .recordingHud]
    )
    func overflowRouteClampsExcessiveHeights(route: Route) throws {
        let (controls, roles) = try routeInputs(route)
        let heights = Dictionary(uniqueKeysWithValues: controls.map { ($0.a11y, 900) })
        let layout = try SnapshotWalker.layoutNodes(
            route: route, controls: controls, roles: roles, heights: heights
        )
        let contentWidth = Int(route.width.rounded()) - 24
        #expect(layout.clampedIdentifiers.count == controls.count)
        #expect(layout.nodes.count == controls.count)
        #expect(layout.nodes.allSatisfy { node in
            node.x == 12 && node.width == contentWidth
                && node.y >= 0 && node.y + node.height <= Int(route.height.rounded())
        })
    }

    @Test("accessibility nodes take registry roles and reject an id mismatch")
    func accessibilityNodesUseRegistryRoles() throws {
        let route = Route.dashboard
        let identifier = route.identifier("security-line")
        let walked = [SnapshotNode(
            identifier: identifier, role: "model-role", x: 1, y: 2, width: 30, height: 4
        )]
        let resolved = try SnapshotWalker.resolveAccessibilityNodes(
            walked, visibleIDs: [identifier], roles: [identifier: "status"]
        )
        #expect(resolved == [SnapshotNode(
            identifier: identifier, role: "status", x: 1, y: 2, width: 30, height: 4
        )])
        let other = route.identifier("open-settings")
        #expect(throws: SnapshotError.accessibilityIDMismatch(
            expected: [identifier, other], actual: [identifier]
        )) {
            try SnapshotWalker.resolveAccessibilityNodes(
                walked, visibleIDs: [identifier, other], roles: [identifier: "status", other: "button"]
            )
        }
        #expect(throws: SnapshotError.missingRegistryRole(identifier)) {
            try SnapshotWalker.resolveAccessibilityNodes(walked, visibleIDs: [identifier], roles: [:])
        }
    }
}
