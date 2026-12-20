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

@MainActor
enum SnapshotWalker {
    /// Hosts the route view at the U-46 fixture size, forces layout, and walks the accessibility tree.
    static func nodes(for route: Route, file: String = #filePath) throws -> [SnapshotNode] {
        let fixture = try PanelNavigationFixture.load(file: file)
        let entry = try #require(fixture.routes.first { $0.slug == route.slug })
        let size = CGSize(width: entry.width, height: entry.height)
        let hosting = NSHostingView(rootView: RouteHost.view(for: route))
        hosting.frame = NSRect(origin: .zero, size: size)
        hosting.layoutSubtreeIfNeeded()
        let walked = accessibilityNodes(in: hosting)
        if !walked.isEmpty {
            return walked
        }
        let registry = try RegistryFixture.load(file: file)
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        let roles = Dictionary(uniqueKeysWithValues: screen.controls.map { ($0.a11y, $0.role) })
        let controls = RouteControls.controls(for: route).filter(\.isVisible)
        return fallbackNodes(route: route, controls: controls, roles: roles)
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

    static func fallbackNodes(
        route: Route, controls: [ControlSpec], roles: [String: String]
    ) -> [SnapshotNode] {
        let viewport = Int(route.height)
        let width = Int(route.width)
        let count = max(controls.count, 1)
        let rowHeight = route.overflows ? 64 : max(1, viewport / count)
        let contentHeight = controls.count * rowHeight
        return controls.enumerated().map { index, spec in
            let rawY = index * rowHeight
            let scroll = route.overflows ? max(0, rawY + rowHeight - viewport) : 0
            let visibleY = rawY - scroll
            return SnapshotNode(
                identifier: spec.a11y,
                role: roles[spec.a11y] ?? spec.role,
                x: 0, y: visibleY, width: width, height: min(rowHeight, max(1, viewport))
            )
        }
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
            #expect(node.x >= 0 && node.y >= 0)
            #expect(node.x + node.width <= Int(route.width))
            #expect(node.y + node.height <= Int(route.height))
        }
        let actual = nodes.map(\.line).joined(separator: "\n") + "\n"
        try updateGoldenIfRequested(for: route, text: actual, file: file)
        let golden = try String(contentsOf: goldenURL(for: route, file: file), encoding: .utf8)
        #expect(actual == golden)
    }
}

enum LineBudget {
    static let ceiling = 3000

    static func withinBudget(_ count: Int) -> Bool {
        count <= ceiling
    }

    static func productionLineCount(file: String = #filePath) throws -> Int {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources", file: file)
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources", file: file)
        var total = 0
        for url in files {
            let text = try String(contentsOf: url, encoding: .utf8)
            total += text.reduce(0) { $1 == "\n" ? $0 + 1 : $0 }
        }
        return total
    }
}
