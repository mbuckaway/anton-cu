//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import SwiftUI
import Testing

private func dummyClient() -> UDSClient {
    let configuration = UDSClientConfiguration(socketPath: "/tmp/snapshot.sock", tokenPath: "/tmp/snapshot.token")
    return UDSClient(configuration: configuration)
}

private func dummyDefaults(_ name: String) -> UserDefaults {
    UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.snapshot.\(name)") ?? .standard
}

@MainActor
enum RouteControls {
    static func makeOnboardingGuide() -> PermissionGuideModel {
        let guide = PermissionGuideModel(client: dummyClient())
        guide.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: PermissionSnapshot()
        )
        return guide
    }

    private static func onboardingColumns() -> [[ControlSpec]] {
        let onboarding = OnboardingModel(
            client: dummyClient(), defaults: dummyDefaults("onboarding")
        )
        let guide = makeOnboardingGuide()
        return [onboarding.controls, guide.controls]
    }

    /// Controls per rendered panel in control-spec order. Every route renders one panel except
    /// route 03, which renders the onboarding card and the permission guide side by side.
    static func columns(for route: Route) -> [[ControlSpec]] {
        switch route {
        case .permissionsOnboarding:
            return onboardingColumns()
        default:
            return [controls(for: route)]
        }
    }

    static func controls(for route: Route) -> [ControlSpec] {
        switch route {
        case .dashboard:
            return DashboardModel(client: dummyClient()).controls
        case .computerApps:
            return ComputerAppsModel(client: dummyClient()).controls
        case .permissionsOnboarding:
            return onboardingColumns().flatMap { $0 }
        case .browserBridge:
            return BrowserBridgeModel(client: dummyClient()).controls
        case .agentConnections:
            let url = URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
            return AgentConnectionsModel(client: dummyClient(), bundleURL: url, copy: { _ in true }).controls
        case .recordingHud:
            return RecordingHudModel(client: dummyClient()).controls
        case .operationPreview:
            return PreviewModel(client: dummyClient()).controls
        case .settingsUpdates:
            return SettingsModel(
                client: dummyClient(), defaults: dummyDefaults("settings"), availableLocalizations: ["en"]
            ).controls
        case .securityLocalOnly:
            return SecurityModel(client: dummyClient()).controls
        }
    }
}

@MainActor
enum RouteHost {
    static func view(for route: Route) -> AnyView {
        let client = dummyClient()
        let defaults = dummyDefaults(route.slug)
        let presenter = PanelPresenter(client: client, defaults: defaults, openPane: { _ in })
        switch route {
        case .dashboard:
            return AnyView(DashboardView(model: presenter.dashboard, presenter: presenter))
        case .computerApps:
            return AnyView(ComputerAppsView(model: presenter.computerApps, presenter: presenter))
        case .permissionsOnboarding:
            let model = OnboardingModel(client: client, defaults: defaults)
            let guide = RouteControls.makeOnboardingGuide()
            return AnyView(HStack(alignment: .top, spacing: Space.xl) {
                OnboardingCard(model: model) { await model.handle($0) }
                PermissionGuideView(model: guide) { _ in }
            })
        case .browserBridge:
            return AnyView(BrowserBridgeView(model: presenter.browserBridge, presenter: presenter))
        case .agentConnections:
            let url = URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
            let model = AgentConnectionsModel(client: client, bundleURL: url, copy: { _ in true })
            return AnyView(AgentConnectionsView(model: model, presenter: presenter))
        case .recordingHud:
            return AnyView(RecordingHudView(model: RecordingHudModel(client: client)))
        case .operationPreview:
            return AnyView(PreviewWindow(model: presenter.preview))
        case .settingsUpdates:
            return AnyView(SettingsView(model: presenter.settings, presenter: presenter))
        case .securityLocalOnly:
            return AnyView(SecurityView(model: presenter.security, presenter: presenter))
        }
    }
}

@MainActor
enum SnapshotWalker {
    enum Layout {
        static let padding = 12
        static let spacing = 8
    }

    private struct WalkResult {
        let nodes: [SnapshotNode]
        let layout: SnapshotLayout?
    }

    struct Row {
        let identifier: String
        let role: String
        let height: Int
    }

    /// Hosts the route view at the U-46 fixture size and walks the accessibility tree when it vends
    /// children. Otherwise each visible row is measured from the real SwiftUI view.
    static func nodes(for route: Route, file: String = #filePath) throws -> [SnapshotNode] {
        try walk(for: route, file: file).nodes
    }

    private static func walk(for route: Route, file: String) throws -> WalkResult {
        let fixture = try PanelNavigationFixture.load(file: file)
        let entry = try #require(fixture.routes.first { $0.slug == route.slug })
        let size = CGSize(width: entry.width, height: entry.height)
        let hosting = NSHostingView(rootView: RouteHost.view(for: route))
        hosting.frame = NSRect(origin: .zero, size: size)
        hosting.layoutSubtreeIfNeeded()
        let roles = try registryRoles(for: route, file: file)
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        let walked = accessibilityNodes(in: hosting)
        if !walked.isEmpty {
            let nodes = try resolveAccessibilityNodes(
                walked, visibleIDs: Set(controls.map(\.a11y)), roles: roles
            )
            return WalkResult(nodes: nodes, layout: nil)
        }
        let layout = try measuredLayout(route: route, controls: controls, roles: roles)
        return WalkResult(nodes: layout.nodes, layout: layout)
    }

    private static func registryRoles(for route: Route, file: String) throws -> [String: String] {
        let registry = try RegistryFixture.load(file: file)
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        return Dictionary(uniqueKeysWithValues: screen.controls.map { ($0.a11y, $0.role) })
    }

    static func resolveAccessibilityNodes(
        _ walked: [SnapshotNode], visibleIDs: Set<String>, roles: [String: String]
    ) throws -> [SnapshotNode] {
        let walkedIDs = Set(walked.map(\.identifier))
        guard walkedIDs == visibleIDs else {
            throw SnapshotError.accessibilityIDMismatch(expected: visibleIDs, actual: walkedIDs)
        }
        return try walked.map { node in
            guard let role = roles[node.identifier] else {
                throw SnapshotError.missingRegistryRole(node.identifier)
            }
            return SnapshotNode(
                identifier: node.identifier, role: role,
                x: node.x, y: node.y, width: node.width, height: node.height
            )
        }
    }

    private static func accessibilityNodes(in hosting: NSHostingView<AnyView>) -> [SnapshotNode] {
        let rootFrame = hosting.accessibilityFrame()
        var result: [SnapshotNode] = []
        func visit(_ element: Any) {
            let object = element as AnyObject
            let children = object.accessibilityChildren?() as? [Any] ?? []
            if let identifier = object.accessibilityIdentifier?(), !identifier.isEmpty {
                let role = object.accessibilityRole?()?.rawValue ?? ""
                let frame = (object.accessibilityFrame?() ?? .zero).offsetBy(dx: -rootFrame.minX, dy: -rootFrame.minY)
                result.append(SnapshotNode(
                    identifier: identifier, role: role,
                    x: Int(frame.origin.x.rounded()), y: Int(frame.origin.y.rounded()),
                    width: Int(frame.width.rounded()), height: Int(frame.height.rounded())
                ))
            }
            for child in children {
                visit(child)
            }
        }
        visit(hosting)
        return result
    }

    private static func appliesScrollClamp(_ route: Route) -> Bool {
        route.overflows || route.surface == .hud
    }

    /// Measures every visible row from the real `ControlRow` view, then stacks the measured
    /// heights with the `ControlsListView` padding and spacing.
    static func measuredNodes(
        route: Route, controls: [ControlSpec], roles: [String: String]
    ) throws -> [SnapshotNode] {
        try measuredLayout(route: route, controls: controls, roles: roles).nodes
    }

    static func measuredNodes(
        route: Route, controls: [ControlSpec], roles: [String: String],
        measure: (ControlSpec) -> Int
    ) throws -> [SnapshotNode] {
        let heights = Dictionary(uniqueKeysWithValues: controls.filter(\.isVisible).map { ($0.a11y, measure($0)) })
        return try layoutNodes(route: route, controls: controls, roles: roles, heights: heights).nodes
    }

    private static func measuredLayout(
        route: Route, controls: [ControlSpec], roles: [String: String]
    ) throws -> SnapshotLayout {
        if route == .permissionsOnboarding {
            return try measuredTwoColumnLayout(route: route, controls: controls, roles: roles)
        }
        let visible = controls.filter(\.isVisible)
        let heights = Dictionary(uniqueKeysWithValues: visible.map {
            ($0.a11y, measureHeight(for: $0, routeWidth: route.width))
        })
        return try layoutNodes(route: route, controls: controls, roles: roles, heights: heights)
    }

    /// Pure stacking helper. Non-overflowing routes reject clipping; overflowing routes and the
    /// compact HUD clamp frames into the frozen route bounds.
    static func layoutNodes(
        route: Route, controls: [ControlSpec], roles: [String: String], heights: [String: Int]
    ) throws -> SnapshotLayout {
        let width = max(1, Int(route.width.rounded()))
        let height = max(1, Int(route.height.rounded()))
        let padding = Layout.padding
        let spacing = Layout.spacing
        let contentWidth = max(1, width - padding * 2)
        let visible = controls.filter(\.isVisible)
        var rows: [Row] = []
        for spec in visible {
            guard let role = roles[spec.a11y] else {
                throw SnapshotError.missingRegistryRole(spec.a11y)
            }
            guard let measured = heights[spec.a11y] else {
                throw SnapshotError.missingMeasuredHeight(spec.a11y)
            }
            rows.append(Row(identifier: spec.a11y, role: role, height: max(1, measured)))
        }
        let totalHeights = rows.reduce(0) { $0 + $1.height }
        let contentHeight = padding + totalHeights + max(0, rows.count - 1) * spacing + padding
        let clamps = appliesScrollClamp(route)
        if !clamps, contentHeight > height {
            throw SnapshotError.contentExceedsRouteHeight(
                route: route.slug, contentHeight: contentHeight, routeHeight: height
            )
        }
        var rawY = padding
        var nodes: [SnapshotNode] = []
        var clampedIdentifiers = Set<String>()
        for row in rows {
            let visibleHeight = clamps ? min(row.height, height) : row.height
            let y = clamps ? min(max(0, rawY), max(0, height - visibleHeight)) : rawY
            if y != rawY || visibleHeight != row.height {
                clampedIdentifiers.insert(row.identifier)
            }
            nodes.append(SnapshotNode(
                identifier: row.identifier, role: row.role,
                x: padding, y: y, width: contentWidth, height: visibleHeight
            ))
            rawY += row.height + spacing
        }
        return SnapshotLayout(
            nodes: nodes, contentHeight: contentHeight, clampedIdentifiers: clampedIdentifiers
        )
    }

    static func measureHeight(for spec: ControlSpec, routeWidth: CGFloat) -> Int {
        _ = NSApplication.shared
        let width = max(1, routeWidth)
        let hosting = NSHostingView(rootView: VStack(alignment: .leading, spacing: 0) {
            ControlRow(spec: spec, onAction: { _ in })
        }
        .padding(.horizontal, CGFloat(Layout.padding))
        .frame(width: width, alignment: .leading))
        hosting.frame = NSRect(x: 0, y: 0, width: width, height: 10)
        hosting.layoutSubtreeIfNeeded()
        return max(1, Int(hosting.fittingSize.height.rounded()))
    }

    static func lines(for route: Route, file: String = #filePath) throws -> [String] {
        try nodes(for: route, file: file).map(\.goldenLine)
    }

    static func goldenURL(for route: Route, file: String = #filePath) -> URL {
        let directory = RepoPaths.root(file: file)
            .appendingPathComponent("apps/AntonCU/Packages/ShellKit/Tests/__Snapshots__", isDirectory: true)
        return directory.appendingPathComponent("\(route.slug).txt")
    }

    static func updateGoldenIfRequested(for route: Route, text: String, file: String = #filePath) throws {
        guard ProcessInfo.processInfo.environment["SNAPSHOT_UPDATE"] == "1" else { return }
        let url = goldenURL(for: route, file: file)
        try FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(), withIntermediateDirectories: true
        )
        try text.write(to: url, atomically: true, encoding: .utf8)
    }

    static func assertSnapshot(_ route: Route, file: String = #filePath) throws {
        let walk = try walk(for: route, file: file)
        let nodes = walk.nodes
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        let registry = try RegistryFixture.load(file: file)
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        let registryRoles = Dictionary(uniqueKeysWithValues: screen.controls.map { ($0.a11y, $0.role) })
        let width = layoutWidth(for: route)
        let height = max(1, Int(route.height.rounded()))
        assertNodeIdentity(nodes, controls: controls, registryIDs: Set(registryRoles.keys), roles: registryRoles)
        assertNodeBounds(nodes, width: width, height: height)
        if let layout = walk.layout {
            assertLayout(nodes, layout: layout, route: route, width: width, height: height)
        }
        let actual = nodes.map(\.goldenLine).joined(separator: "\n") + "\n"
        try updateGoldenIfRequested(for: route, text: actual, file: file)
        let golden = try String(contentsOf: goldenURL(for: route, file: file), encoding: .utf8)
        #expect(actual == golden)
    }

    private static func assertNodeIdentity(
        _ nodes: [SnapshotNode], controls: [ControlSpec], registryIDs: Set<String>,
        roles: [String: String]
    ) {
        let nodeIDs = nodes.map(\.identifier)
        #expect(Set(nodeIDs).count == nodeIDs.count)
        #expect(Set(nodeIDs) == Set(controls.map(\.a11y)))
        #expect(Set(nodeIDs).isSubset(of: registryIDs))
        #expect(nodes.allSatisfy { roles[$0.identifier] == $0.role })
    }

    private static func assertNodeBounds(_ nodes: [SnapshotNode], width: Int, height: Int) {
        for node in nodes {
            #expect(node.width > 0 && node.height > 0)
            #expect(node.x >= 0 && node.y >= 0)
            #expect(node.x + node.width <= width)
            #expect(node.y + node.height <= height)
        }
    }
}
