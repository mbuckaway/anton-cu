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
    static func controls(for route: Route) -> [ControlSpec] {
        switch route {
        case .dashboard:
            return DashboardModel(client: dummyClient()).controls
        case .computerApps:
            return ComputerAppsModel(client: dummyClient()).controls
        case .permissionsOnboarding:
            return OnboardingModel(client: dummyClient(), defaults: dummyDefaults("onboarding")).controls
        case .browserBridge:
            return BrowserBridgeModel(client: dummyClient()).controls
        case .agentConnections:
            let url = URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
            return AgentConnectionsModel(client: dummyClient(), bundleURL: url, copy: { _ in true }).controls
        case .recordingHud:
            return RecordingHudModel().controls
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
            return AnyView(OnboardingCard(model: model) { await model.handle($0) })
        case .browserBridge:
            return AnyView(BrowserBridgeView(model: presenter.browserBridge))
        case .agentConnections:
            let url = URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
            let model = AgentConnectionsModel(client: client, bundleURL: url, copy: { _ in true })
            return AnyView(AgentConnectionsView(model: model))
        case .recordingHud:
            return AnyView(RecordingHudView(model: RecordingHudModel()))
        case .operationPreview:
            return AnyView(PreviewWindow(model: presenter.preview))
        case .settingsUpdates:
            return AnyView(SettingsView(model: presenter.settings, presenter: presenter))
        case .securityLocalOnly:
            return AnyView(SecurityView(model: presenter.security))
        }
    }
}

struct SnapshotNode: Equatable {
    let identifier: String
    let role: String
    let x: Int
    let y: Int
    let width: Int
    let height: Int

    var line: String {
        "\(identifier)|\(role)|\(x),\(y),\(width),\(height)"
    }
}

enum SnapshotError: Error, Equatable {
    case missingRegistryRole(String)
    case accessibilityIDMismatch(expected: Set<String>, actual: Set<String>)
}

@MainActor
enum SnapshotWalker {
    private enum Layout {
        static let padding = 12
        static let spacing = 8
    }

    /// Hosts the route view at the U-46 fixture size and walks the accessibility tree when it vends
    /// children. Otherwise each visible row is measured from the real SwiftUI view.
    static func nodes(for route: Route, file: String = #filePath) throws -> [SnapshotNode] {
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
            return try resolveAccessibilityNodes(
                walked, visibleIDs: Set(controls.map(\.a11y)), roles: roles
            )
        }
        return try measuredNodes(route: route, controls: controls, roles: roles)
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

    /// Measures every visible row from the real `ControlRow` view, stacks them with the
    /// `ControlsListView` padding and spacing, then clamps frames into the route bounds.
    static func measuredNodes(
        route: Route, controls: [ControlSpec], roles: [String: String]
    ) throws -> [SnapshotNode] {
        let width = max(1, Int(route.width.rounded()))
        let height = max(1, Int(route.height.rounded()))
        let padding = Layout.padding
        let spacing = Layout.spacing
        let contentWidth = max(1, width - padding * 2)
        let x = min(padding, max(0, width - contentWidth))
        let nodeWidth = min(contentWidth, max(1, width - x))
        var rawY = padding
        var result: [SnapshotNode] = []
        for spec in controls.filter(\.isVisible) {
            guard let role = roles[spec.a11y] else {
                throw SnapshotError.missingRegistryRole(spec.a11y)
            }
            let measured = measureHeight(for: spec, routeWidth: route.width)
            let visibleHeight = min(measured, height)
            let maxY = max(0, height - visibleHeight)
            let y = min(max(0, rawY), maxY)
            result.append(SnapshotNode(
                identifier: spec.a11y, role: role,
                x: x, y: y, width: nodeWidth, height: visibleHeight
            ))
            rawY += measured + spacing
        }
        return result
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
        try nodes(for: route, file: file).map(\.line)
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
        let nodes = try nodes(for: route, file: file)
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        let registry = try RegistryFixture.load(file: file)
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        let registryIDs = Set(screen.controls.map(\.a11y))
        let nodeIDs = nodes.map(\.identifier)
        #expect(Set(nodeIDs).count == nodeIDs.count)
        #expect(Set(nodeIDs) == Set(controls.map(\.a11y)))
        #expect(Set(nodeIDs).isSubset(of: registryIDs))
        for node in nodes {
            #expect(node.width > 0 && node.height > 0)
            #expect(node.x >= 0 && node.y >= 0)
            #expect(node.x + node.width <= Int(route.width.rounded()))
            #expect(node.y + node.height <= Int(route.height.rounded()))
        }
        let actual = nodes.map(\.line).joined(separator: "\n") + "\n"
        try updateGoldenIfRequested(for: route, text: actual, file: file)
        let golden = try String(contentsOf: goldenURL(for: route, file: file), encoding: .utf8)
        #expect(actual == golden)
    }
}
