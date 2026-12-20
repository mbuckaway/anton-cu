//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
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
enum SnapshotWalker {
    static let rowHeight = 64

    /// Walks every control in route order and scrolls the four overflowing routes into view.
    static func lines(for route: Route, controls: [ControlSpec]) -> [String] {
        let viewport = Int(route.height)
        let width = Int(route.width)
        return controls.enumerated().map { index, spec in
            let rawY = index * rowHeight
            let scroll = route.overflows ? max(0, rawY + rowHeight - viewport) : 0
            let visibleY = rawY - scroll
            return "\(spec.a11y)|\(spec.role)|0,\(visibleY),\(width),\(rowHeight)"
        }
    }

    static func goldenText(for route: Route) -> String {
        lines(for: route, controls: RouteControls.controls(for: route)).joined(separator: "\n") + "\n"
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
        let controls = RouteControls.controls(for: route)
        let registry = try RegistryFixture.load(file: file)
        let screen = try #require(registry.screens.first { $0.route == route.slug })
        #expect(controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(Set(controls.map(\.a11y)) == Set(screen.controls.map(\.a11y)))
        let actual = lines(for: route, controls: controls).joined(separator: "\n") + "\n"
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
