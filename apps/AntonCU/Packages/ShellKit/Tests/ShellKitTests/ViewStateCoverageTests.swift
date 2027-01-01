//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import SwiftUI
import Testing

@MainActor
@Suite(.serialized) struct ViewStateCoverageTests {
    private func render<V: View>(_ view: V) {
        _ = NSApplication.shared
        let hosting = NSHostingView(rootView: view)
        hosting.frame = NSRect(x: 0, y: 0, width: 560, height: 736)
        hosting.layoutSubtreeIfNeeded()
        _ = hosting.fittingSize
    }

    private func makeServer(
        _ environment: TestEnvironment, status: String
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = ["status.get": [.ok(status)]]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    private func presenter(_ environment: TestEnvironment) -> PanelPresenter {
        let suite = "io.github.mbuckaway.anton-cu.viewstate.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite) ?? .standard
        return PanelPresenter(
            client: environment.client(), defaults: defaults, openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
    }

    @Test("renders dashboard dialogs, notices and the hidden permissions state")
    func rendersDashboardStates() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let status = """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":true,"screen_recording":true},
         "desktop_access":{"state":"available","enabled":true},
         "agents":{"state":"available","detected":[
           {"id":"claude","enabled":true,"installed":true}]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
        let server = try makeServer(environment, status: status)
        defer { server.stop() }
        let model = DashboardModel(
            client: environment.client(), copy: { _ in false },
            safariLaunchDate: { Date(timeIntervalSince1970: 0) }, openSafari: {}
        )
        await model.panelDidOpen()
        model.setLaunchAgentStatus(.failed("Registration failed."))
        let presenter = presenter(environment)
        presenter.show(.dashboard)

        render(DashboardView(model: model, presenter: presenter))
        await model.handle("open-safari-setup")
        render(DashboardView(model: model, presenter: presenter))
        await model.handle("copy-safaridriver-enable")
        await model.handle("close-safari-setup")
        await model.handle("safari-setup-done")
        render(DashboardView(model: model, presenter: presenter))
        await model.handle("toggle-agent-claude")
        render(DashboardView(model: model, presenter: presenter))
        #expect(model.showsPermissionsSection == false)
        #expect(model.safariSetupOpen == false)
        #expect(model.restartPending)
    }

    @Test("renders the panel content view for every panel route")
    func rendersPanelContentRoutes() {
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/antoncu-viewstate-absent.sock",
            tokenPath: "/tmp/antoncu-viewstate-absent.token",
            maxConnectAttempts: 1
        )
        let defaults = UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.panelcontent.\(UUID().uuidString)")
        let presenter = PanelPresenter(
            client: UDSClient(configuration: configuration), defaults: defaults ?? .standard,
            openPane: { _ in }, relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )

        for route in Route.allCases where route.isPanelRoute {
            presenter.show(route)
            render(PanelContentView(presenter: presenter))
        }

        #expect(presenter.currentRoute.isPanelRoute)
    }

    @Test("renders detected agents, copy outcomes and errors")
    func rendersAgentConnectionStates() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let status = """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":true,"screen_recording":false},
         "desktop_access":{"state":"available","enabled":true},
         "agents":{"state":"available","detected":[
           {"id":"claude","enabled":true,"installed":true},
           {"id":"codex","enabled":false,"installed":true}]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
        let server = try makeServer(environment, status: status)
        defer { server.stop() }
        let model = AgentConnectionsModel(
            client: environment.client(),
            bundleURL: URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true),
            copy: { _ in false }
        )
        await model.panelDidOpen()
        await model.handle("copy-mcp-command")
        await model.handle("toggle-agent-claude")
        await model.handle("check-updates")
        await model.handle("unknown")
        let presenter = presenter(environment)
        presenter.show(.agentConnections)

        render(AgentConnectionsView(model: model, presenter: presenter))

        #expect(model.agents.count == 2)
        #expect(model.errorKeys.contains("agents.copy-error"))
    }
}
