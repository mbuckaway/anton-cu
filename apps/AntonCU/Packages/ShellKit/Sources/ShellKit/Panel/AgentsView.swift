//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

enum CopyOutcome: Equatable, Sendable {
    case idle
    case copied
    case error
}

enum PasteboardWriter {
    static func copy(_ text: String) -> Bool {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        return pasteboard.setString(text, forType: .string)
    }
}

@MainActor
@Observable
final class AgentConnectionsModel {
    private let client: UDSClient
    private let bundleURL: URL
    private let copy: (String) -> Bool
    private(set) var agents: [AgentRowState] = []
    private(set) var copyStates: [String: CopyOutcome] = [:]

    init(
        client: UDSClient,
        bundleURL: URL = Bundle.main.bundleURL,
        copy: @escaping (String) -> Bool = PasteboardWriter.copy
    ) {
        self.client = client
        self.bundleURL = bundleURL
        self.copy = copy
    }

    var mcpCommand: String {
        bundleURL.appendingPathComponent("Contents/MacOS/anton-cu").path
    }

    var mcpBlock: String {
        #"{"command":"\#(mcpCommand)","args":["mcp"]}"#
    }

    let kimiConfigBlock = #"{"mcpServers":{"safari-mcp":{"command":"/usr/bin/safaridriver","args":["--mcp"]}}}"#
    func panelDidOpen() async {
        await refresh()
    }

    func close() async {
        await client.close()
    }

    func refresh() async {
        do {
            let reply = try await client.admin(op: "status.get", args: nil)
            agents = reply.value.map { StatusSnapshot(json: $0).agents ?? [] } ?? []
        } catch {
            agents = []
        }
    }

    func handle(_ testID: String) async {
        switch testID {
        case "rescan-agents":
            await refresh()
        case "copy-mcp-command":
            performCopy(testID, mcpCommand)
        case "copy-mcp-json":
            performCopy(testID, mcpBlock)
        case "toggle-agent-claude", "toggle-agent-codex", "toggle-agent-gemini", "toggle-agent-kimi":
            performCopy(testID, mcpBlock)
        case "check-updates":
            _ = try? await client.admin(op: "update.check", args: nil)
        default:
            break
        }
    }

    private func performCopy(_ testID: String, _ text: String) {
        copyStates[testID] = copy(text) ? .copied : .error
    }

    var texts: [TextSpec] {
        ["agents.subtitle", "agents.segment.a11y", "agents.section.detected", "agents.agent-other.subtitle",
         "agents.note.restart", "agents.section.mcp-setup", "agents.mcp-setup.intro", "agents.mcp-setup.note",
         "agents.section.kimi", "agents.kimi.body", "agents.kimi.note",
         "panel.agent.detail.kimi-installed", "agents.copy-error"].map { TextSpec($0) }
    }

    private func detailKey(_ testID: String) -> String {
        agents.first { $0.testID == testID }?.detailKey ?? "state.agent.not-detected"
    }

    private func stateVariant(_ testID: String) -> Int {
        switch copyStates[testID] ?? .idle {
        case .idle: return 0
        case .copied: return 1
        case .error: return 2
        }
    }

    var controls: [ControlSpec] {
        let r = Route.agentConnections
        return [
            ctl(r, "agent-connections", "group", "panel", "agents.title"),
            ctl(r, "agents-detected", "status", "group", "agents.detected", vis: !agents.isEmpty),
            ctl(r, "agents-none", "status", "group", "agents.none", vis: agents.isEmpty),
            ctl(r, "agent-claude", "row", "row", "agents.agent-claude", v: detailKey("agent-claude")),
            ctl(r, "agent-codex", "row", "row", "agents.agent-codex", v: detailKey("agent-codex")),
            ctl(r, "agent-gemini", "row", "row", "agents.agent-gemini", v: detailKey("agent-gemini")),
            ctl(r, "agent-kimi", "row", "row", "agents.agent-kimi", v: detailKey("agent-kimi")),
            ctl(r, "agent-other", "row", "row", "agents.agent-other", v: "state.agent.not-detected"),
            ctl(r, "toggle-agent-claude", "button", "row", "agents.toggle-claude",
                tag: stateVariant("toggle-agent-claude")),
            ctl(r, "toggle-agent-codex", "button", "row", "agents.toggle-codex",
                tag: stateVariant("toggle-agent-codex")),
            ctl(r, "toggle-agent-gemini", "button", "row", "agents.toggle-gemini",
                tag: stateVariant("toggle-agent-gemini")),
            ctl(r, "toggle-agent-kimi", "button", "row", "agents.toggle-kimi", tag: stateVariant("toggle-agent-kimi")),
            ctl(r, "rescan-agents", "button", "button", "agents.rescan", vis: agents.isEmpty),
            ctl(r, "copy-mcp-command", "button", "button", "agents.copy-command",
                tag: stateVariant("copy-mcp-command")),
            ctl(r, "copy-mcp-json", "button", "button", "agents.copy-json", tag: stateVariant("copy-mcp-json")),
            ctl(r, "check-updates", "button", "button", "agents.check-updates"),
        ]
    }
}

struct AgentConnectionsView: View {
    let model: AgentConnectionsModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await model.handle(testID)
        }
        .frame(width: Route.agentConnections.width, height: Route.agentConnections.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
    }
}
