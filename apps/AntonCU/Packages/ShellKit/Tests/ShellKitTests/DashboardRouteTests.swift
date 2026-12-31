//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct DashboardRouteTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false,
       "input_monitoring":"not_required","full_disk_access":"needs_action"},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[
       {"id":"claude","enabled":true,"installed":true},
       {"id":"codex","enabled":true,"installed":true},
       {"id":"gemini","enabled":true,"installed":true},
       {"id":"kimi","enabled":true,"installed":true}]},
     "recording":{"state":"idle"},"update":{"state":"idle"}}
    """

    private func makeServer(
        _ environment: TestEnvironment,
        admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @Test("ui01_panel_dashboard")
    func ui01_panel_dashboard() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [
                .ok(Self.statusJSON),
                .ok(Self.statusJSON.replacingOccurrences(of: "\"enabled\":true", with: "\"enabled\":false")),
            ],
            "desktop_access.set": [.ok(#"{"ok":true,"enabled":false}"#)],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())
        await model.panelDidOpen()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "01-panel-dashboard" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 27)
        #expect(server.adminRequestCount(op: "status.get") == 1)

        #expect(model.permissionSummaryKey == "panel.permissions.summary")
        #expect(model.permissionSummaryVariant == 1)
        let securityLine = try #require(model.controls.first { $0.testID == "security-line" })
        #expect(securityLine.copyKey == "panel.security-line")
        let securityCopy = try #require(try CatalogFixture.value(for: "panel.security-line"))
        #expect(securityCopy.contains("Local only"))
        #expect(securityCopy.contains("nothing leaves this Mac"))
        #expect(securityLine.a11y == "anton-cu.panel-dashboard.security-line")

        #expect(model.agentRows.map(\.testID) == ["agent-claude", "agent-codex", "agent-gemini", "agent-kimi"])
        #expect(model.agentRows.allSatisfy { $0.isEnabled })
        #expect(model.agentRows.last?.detailKey == "panel.agent.detail.kimi-session")
        #expect(model.agentRows.first?.detailKey == "panel.agent.detail.restart")

        await model.handle("toggle-computer-apps")
        #expect(server.adminRequestCount(op: "status.get") == 2)
        #expect(server.adminRequestCount(op: "desktop_access.set") == 1)
        let setArgs = try #require(server.adminRequest(op: "desktop_access.set")?["args"] as? [String: Any])
        #expect(setArgs["enabled"] as? Bool == false)
        #expect(model.desktopAccess == .off)
    }

    @Test("requests status.get only while the panel is visible")
    func noRequestWhileHidden() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: ["status.get": [.ok(Self.statusJSON)]])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()
        #expect(server.adminRequestCount(op: "status.get") == 1)
        model.panelDidHide()
        await model.refreshStatus()
        #expect(server.adminRequestCount(op: "status.get") == 1)
    }

    @Test("renders a typed unavailable state when the service is disconnected")
    func disconnectedRendersUnavailable() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = DashboardModel(client: environment.client(maxAttempts: 1))

        await model.panelDidOpen()

        #expect(model.statusError == .disconnected)
        #expect(model.statusError?.copyKey == "error.disconnected")
        #expect(model.controls.count == 27)
        #expect(model.agentRows.isEmpty)
    }

    private func statusJSON(updateState: String) -> String {
        """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":true,"screen_recording":false,
           "input_monitoring":"not_required","full_disk_access":"needs_action"},
         "desktop_access":{"state":"available","enabled":true},
         "agents":{"state":"available","detected":[
           {"id":"claude","enabled":true,"installed":true},
           {"id":"codex","enabled":true,"installed":true},
           {"id":"gemini","enabled":true,"installed":true},
           {"id":"kimi","enabled":true,"installed":true}]},
         "recording":{"state":"idle"},"update":{"state":"\(updateState)"}}
        """
    }

    @Test(
        "ignores the placeholder status.get update field in the dashboard badge and footer",
        arguments: ["unknown", "idle", "available", "checking", "verifying", "applying", "failed", "up-to-date"]
    )
    func dashboardIgnoresStatusUpdate(serviceState: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(updateState: serviceState))],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        let control = try #require(model.controls.first { $0.testID == "check-updates" })
        #expect(control.valueKey == "state.update.up-to-date")
        #expect(control.copyKey == "panel.check-updates")
        #expect(control.isEnabled == true)
        #expect(model.updateStateKey == "state.update.up-to-date")
        #expect(model.footerKeys == ["common.footer.version", "state.update.up-to-date"])
        #expect(model.controls.count == 27)
        let copy = try #require(try CatalogFixture.value(for: "state.update.up-to-date"))
        #expect(!copy.isEmpty)
    }

    @Test("checkUpdates consumes the update.check reply and keeps it after the status refresh")
    func checkUpdatesConsumesReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(updateState: "unknown")), .ok(statusJSON(updateState: "failed"))],
            "update.check": [.ok(#"{"ok":true,"state":"available"}"#)],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())
        await model.panelDidOpen()
        #expect(server.adminRequestCount(op: "status.get") == 1)
        #expect(model.updateStateKey == "state.update.up-to-date")

        await model.handle("check-updates")

        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(server.adminRequestCount(op: "status.get") == 2)
        #expect(model.actionError == nil)
        #expect(model.updateStateKey == "state.update.available")
        #expect(model.footerKeys.last == "state.update.available")
        #expect(model.controls.first { $0.testID == "check-updates" }?.valueKey == "state.update.available")
    }

    @Test("checkUpdates maps a refused check to failed with an error copy")
    func checkUpdatesFailure() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(updateState: "idle"))],
            "update.check": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())
        await model.panelDidOpen()

        await model.handle("check-updates")

        #expect(model.actionError == .invalidRequest)
        #expect(model.updateStateKey == "state.update.failed")
        #expect(model.errorKeys.contains("error.invalid_request"))
        #expect(server.adminRequestCount(op: "status.get") == 1)
    }

    @Test("renders the version and update-state footer without adding a control")
    func dashboardFooter() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(updateState: "up-to-date"))],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())
        await model.panelDidOpen()

        #expect(model.footerKeys == ["common.footer.version", "state.update.up-to-date"])
        #expect(model.runtimeVersion == "0.7.10")
        #expect(model.controls.map(\.copyKey).contains("panel.check-updates"))
        #expect(model.controls.count == 27)
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/DashboardView.swift"
        )
        #expect(viewSource.contains("model.updateStateKey"))
        #expect(viewSource.contains("model.footerVersion"))
        #expect(!viewSource.contains("\"common.footer.version\""))
    }

    @Test("shows the empty-agents copy when the service detects no agents")
    func noAgentsCopy() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let empty = """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":true,"screen_recording":false},
         "desktop_access":{"state":"available","enabled":true},
         "agents":{"state":"available","detected":[]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
        let server = try makeServer(environment, admin: ["status.get": [.ok(empty)]])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        #expect(model.agentRows.isEmpty)
        #expect(model.emptyAgentsKey == "panel.empty.agents")
    }

    @Test("quit exposes the quit control and invokes the injected host action")
    func quitInvokesHostAction() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var quitCalls = 0
        let model = DashboardModel(
            client: environment.client(maxAttempts: 1),
            quit: { quitCalls += 1 }
        )
        let control = try #require(model.controls.first { $0.testID == "quit" })
        #expect(control.a11y == "anton-cu.panel-dashboard.quit")
        #expect(control.copyKey == "panel.quit")
        #expect(control.a11yLabelKey == "panel.quit")
        #expect(control.isVisible)
        await model.handle("quit")
        #expect(quitCalls == 1)
    }
}
