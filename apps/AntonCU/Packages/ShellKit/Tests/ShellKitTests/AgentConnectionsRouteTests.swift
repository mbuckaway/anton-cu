//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct AgentConnectionsRouteTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[
       {"id":"claude","enabled":true,"installed":true},
       {"id":"codex","enabled":true,"installed":true},
       {"id":"gemini","enabled":true,"installed":true},
       {"id":"kimi","enabled":true,"installed":true}]},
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

    private func assertBlocks(_ model: AgentConnectionsModel) throws {
        #expect(model.mcpCommand == "/opt/AntonCU.app/Contents/MacOS/anton-cu")
        let block = try #require(
            try JSONSerialization.jsonObject(with: Data(model.mcpBlock.utf8)) as? [String: Any]
        )
        #expect(block["command"] as? String == "/opt/AntonCU.app/Contents/MacOS/anton-cu")
        #expect(block["args"] as? [String] == ["mcp"])
        let kimi = try #require(
            try JSONSerialization.jsonObject(with: Data(model.kimiConfigBlock.utf8)) as? [String: Any]
        )
        let servers = try #require(kimi["mcpServers"] as? [String: Any])
        let entry = try #require(servers["safari-mcp"] as? [String: Any])
        #expect(entry["command"] as? String == "/usr/bin/safaridriver")
        #expect(entry["args"] as? [String] == ["--mcp"])
        #expect(entry["type"] == nil)
        #expect(entry["transport"] == nil)
    }

    @Test("ui05_agent_connections")
    func ui05_agent_connections() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: ["status.get": [.ok(Self.statusJSON)]])
        defer { server.stop() }
        let bundle = URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
        var copied = ""
        let model = AgentConnectionsModel(client: environment.client(), bundleURL: bundle) { text in
            copied = text
            return true
        }
        await model.panelDidOpen()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "05-agent-connections" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 16)
        #expect(model.controls.last?.testID == "check-updates")
        #expect(model.agents.map(\.testID) == ["agent-claude", "agent-codex", "agent-gemini", "agent-kimi"])
        #expect(model.controls.first { $0.testID == "agents-detected" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "agents-none" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "agents-detected" }?.isOn == true)
        #expect(model.controls.first { $0.testID == "agents-none" }?.isOn == false)

        try assertBlocks(model)
        #expect(model.texts.map(\.copyKey).contains("agents.kimi.body"))
        #expect(model.texts.map(\.copyKey).contains("agents.kimi.note"))
        #expect(model.texts.map(\.copyKey).contains("panel.agent.detail.kimi-installed"))
        #expect(try CatalogFixture.value(for: "agents.copy-error") != nil)

        #expect(!model.texts.map(\.copyKey).contains("agents.copy-error"))
        await model.handle("copy-mcp-command")
        #expect(copied == model.mcpCommand)
        #expect(model.copyStates["copy-mcp-command"] == .copied)
        #expect(!model.texts.map(\.copyKey).contains("agents.copy-error"))
        await model.handle("toggle-agent-claude")
        #expect(model.copyStates["toggle-agent-claude"] == .copied)
        let ops = Set(server.adminRequests(op: "status.get").count > 0 ? ["status.get"] : [])
        #expect(!ops.isEmpty)
        #expect(server.adminRequestCount(op: "mcp.safari.set") == 0)
        #expect(server.adminRequestCount(op: "desktop_access.set") == 0)
    }

    @Test("clipboard failure renders the error state with no partial success")
    func clipboardFailureRendersError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = AgentConnectionsModel(
            client: environment.client(),
            bundleURL: URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
        ) { _ in false }
        await model.panelDidOpen()

        #expect(!model.texts.map(\.copyKey).contains("agents.copy-error"))
        await model.handle("copy-mcp-json")

        #expect(model.copyStates["copy-mcp-json"] == .error)
        #expect(model.copyStates.values.contains(.copied) == false)
        #expect(model.copyStates.values.contains(.error))
        #expect(model.texts.map(\.copyKey).contains("agents.copy-error"))
        #expect(model.controls.first { $0.testID == "copy-mcp-json" }?.valueVariant == 2)
    }

    @Test("renders Detected/None and reissues status.get on rescan")
    func detectedNoneAndRescan() async throws {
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
        let model = AgentConnectionsModel(
            client: environment.client(),
            bundleURL: URL(fileURLWithPath: "/opt/AntonCU.app", isDirectory: true)
        ) { _ in true }
        await model.panelDidOpen()

        #expect(model.agents.isEmpty)
        #expect(model.controls.first { $0.testID == "agents-none" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "agents-detected" }?.isOn == false)
        #expect(model.controls.first { $0.testID == "agents-none" }?.isOn == true)
        #expect(model.controls.first { $0.testID == "rescan-agents" }?.isVisible == true)
        let openRequest = try #require(server.adminRequest(op: "status.get"))
        let openArgs = try #require(openRequest["args"] as? [String: Any])
        #expect(openArgs["refresh_agents"] == nil)
        await model.handle("rescan-agents")
        #expect(server.adminRequestCount(op: "status.get") == 2)
        let requests = server.adminRequests(op: "status.get")
        let rescanRequest = try #require(requests.last)
        let rescanArgs = try #require(rescanRequest["args"] as? [String: Any])
        #expect(rescanArgs["refresh_agents"] as? Bool == true)
        await model.refresh()
        #expect(server.adminRequestCount(op: "status.get") == 3)
        let refreshRequest = try #require(server.adminRequests(op: "status.get").last)
        let refreshArgs = try #require(refreshRequest["args"] as? [String: Any])
        #expect(refreshArgs["refresh_agents"] == nil)
    }

    @Test("keeps configuration writes out of the agent connections view")
    func noConfigWriteOrPathInView() throws {
        let source = try RepoPaths.text(at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/AgentsView.swift")
        let banned = [
            "FileManager", "write(to:", "createFile", "mcp.safari.set",
            ".claude", ".codex", ".gemini", "/Applications",
        ]
        for token in banned {
            #expect(!source.contains(token))
        }
        #expect(!source.contains("mcp.safari.set"))
    }
}
