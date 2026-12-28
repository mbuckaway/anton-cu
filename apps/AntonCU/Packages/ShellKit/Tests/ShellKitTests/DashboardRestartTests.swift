//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct DashboardRestartTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[]},
     "recording":{"state":"idle"},"update":{"state":"idle"}}
    """

    private func makeServer(
        _ environment: TestEnvironment, admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @Test("restart dialog handles dismiss, Check Again and Open Safari without probing")
    func restartDialogActions() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(Self.statusJSON)],
            "mcp.safari.set": [.ok(#"{"ok":true}"#)],
            "mcp.safari.enable": [.error("safari_restart_required")],
            "mcp.safari.check": [.ok(#"{"ok":true,"state":"enabled"}"#)],
        ])
        defer { server.stop() }
        var launchDateCalls = 0
        var currentLaunch = Date(timeIntervalSince1970: 1000)
        var opened = 0
        let model = DashboardModel(
            client: environment.client(),
            safariLaunchDate: {
                launchDateCalls += 1
                return currentLaunch
            },
            openSafari: { opened += 1 }
        )
        await model.panelDidOpen()

        await model.handle("toggle-safari-mcp")
        #expect(model.restartPending)
        #expect(model.safariLaunchBaseline == currentLaunch)
        #expect(model.controls.first { $0.testID == "restart-safari-dialog" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "check-safari-automation" }?.isEnabled == false)

        await model.handle("check-safari-automation")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 0)

        await model.handle("open-safari")
        #expect(opened == 1)
        #expect(model.restartPending)
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 0)

        await model.handle("dismiss-restart-safari")
        #expect(!model.restartPending)
        #expect(model.actionError == nil)

        await model.handle("toggle-safari-mcp")
        #expect(model.restartPending)
        currentLaunch = Date(timeIntervalSince1970: 2000)
        let callsBefore = launchDateCalls
        await model.handle("check-safari-restart")
        #expect(launchDateCalls == callsBefore + 1)
        #expect(!model.restartPending)
        #expect(model.safariAutomationKey == "state.safari-automation.not-verified")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 0)
        #expect(model.controls.first { $0.testID == "check-safari-automation" }?.isEnabled == true)

        await model.handle("check-safari-automation")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 1)
        #expect(model.safariAutomationKey == "state.safari-automation.enabled")
    }

    @Test("panelDidOpen does not request Safari MCP state after the panel hides during status.get")
    func hideDuringAwaitStopsSecondRequest() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = [
            "status.get": [.ok(Self.statusJSON)],
            "mcp.safari.get": [.ok(#"{"ok":true,"enabled":true}"#)],
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        let adminReplyGate = DispatchSemaphore(value: 0)
        server.adminReplyGate = adminReplyGate
        server.start()
        defer { server.stop() }
        defer { adminReplyGate.signal() }
        let model = DashboardModel(client: environment.client(receiveTimeout: 30))
        let task = Task { await model.panelDidOpen() }
        for _ in 0 ..< 1000 where server.adminRequestCount(op: "status.get") == 0 {
            try await Task.sleep(for: .milliseconds(5))
        }
        // The gate holds the status.get reply until the panel is hidden, so the hide does not
        // depend on how long the test task waits to be scheduled.
        #expect(server.adminRequestCount(op: "status.get") == 1)
        model.panelDidHide()
        adminReplyGate.signal()
        await task.value
        #expect(server.adminRequestCount(op: "mcp.safari.get") == 0)
        #expect(model.safariMCPEnabled == false)
    }

    @Test("renders typed errors through catalog copy keys")
    func typedErrorsRendered() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let offline = DashboardModel(client: environment.client(maxAttempts: 1))
        await offline.panelDidOpen()
        #expect(offline.statusError == .disconnected)
        #expect(offline.errorKeys.contains("error.disconnected"))
        #expect(try CatalogFixture.value(for: "error.disconnected") != nil)

        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = [
            "status.get": [.ok(Self.statusJSON)],
            "desktop_access.set": [.error("desktop_access_denied")],
        ]
        let client = UDSClient(configuration: UDSClientConfiguration(
            socketPath: environment.socketPath, tokenPath: environment.tokenPath,
            maxConnectAttempts: 1, baseRetryDelay: .milliseconds(10), maxRetryDelay: .milliseconds(10),
            receiveTimeout: 1
        ))
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let model = DashboardModel(client: client)
        await model.panelDidOpen()
        await model.handle("toggle-computer-apps")
        #expect(model.actionError == .desktopAccessDenied)
        #expect(model.errorKeys.contains("error.desktop_access_denied"))
    }

    @Test("parses the real service status.get agent shape")
    func realAgentShape() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let real = """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"unavailable"},"desktop_access":{"state":"unknown"},
         "agents":{"state":"available","detected":[
           {"agent":"claude_code","display_name":"Claude Code","ownership":"equivalent","owned":true,
            "enabled":true,"copy_only":false},
           {"agent":"codex","display_name":"Codex","ownership":"absent","owned":false,
            "enabled":false,"copy_only":false},
           {"agent":"gemini","display_name":"Gemini","ownership":"absent","owned":false,
            "enabled":false,"copy_only":false},
           {"agent":"kimi_code","display_name":"Kimi Code","ownership":"absent","owned":false,
            "enabled":false,"copy_only":false}]},
         "recording":{"state":"idle"},"update":{"state":"unknown"}}
        """
        let server = try makeServer(environment, admin: ["status.get": [.ok(real)]])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        #expect(model.statusError == nil)
        #expect(model.agentRows.map(\.testID) == ["agent-claude", "agent-codex", "agent-gemini", "agent-kimi"])
        #expect(model.agentRows.map(\.isEnabled) == [true, false, false, false])
        #expect(model.agentRows.allSatisfy { $0.isInstalled })
        #expect(model.agentRows.first?.detailKey == "panel.agent.detail.restart")
    }
}
