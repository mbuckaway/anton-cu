//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

enum CopyOutcome: Equatable, Sendable {
    case idle, copied, error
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
    private(set) var isVisible = false
    private(set) var agents: [AgentRowState] = []
    private(set) var copyStates: [String: CopyOutcome] = [:]
    private(set) var statusError: AdminError?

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

    var errorKeys: [String] {
        [statusError?.copyKey, copyStates.values.contains(.error) ? "agents.copy-error" : nil].compactMap { $0 }
    }

    var footerVersion: String {
        LocalizedCopy.footerVersion(runtime: nil)
    }

    var updateStateKey: String {
        "state.update.up-to-date"
    }

    func panelDidOpen() async {
        isVisible = true
        await refresh()
    }

    func panelDidHide() {
        isVisible = false
    }

    func refresh() async {
        await loadAgents(args: nil)
    }

    private func loadAgents(args: [String: JSONValue]?) async {
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "status.get", args: args)
            agents = reply.value.map { StatusSnapshot(json: $0).agents ?? [] } ?? []
            statusError = nil
        } catch {
            agents = []
            statusError = error
        }
    }

    func handle(_ testID: String) async {
        switch testID {
        case "rescan-agents":
            await loadAgents(args: ["refresh_agents": .bool(true)])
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
        specs("""
        agents.subtitle agents.segment.a11y agents.section.detected agents.agent-other.subtitle
        agents.note.restart agents.section.mcp-setup agents.mcp-setup.intro agents.mcp-setup.note
        agents.section.kimi agents.kimi.body agents.kimi.note panel.agent.detail.kimi-installed
        """, errorKeys)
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
        let route = Route.agentConnections
        let detected = !agents.isEmpty
        return [
            ctl(route, "agent-connections", "group", "panel", "agents.title"),
            ctl(route, "agents-detected", "status", "group", "agents.detected", on: detected),
            ctl(route, "agents-none", "status", "group", "agents.none", on: !detected),
            ctl(route, "agent-claude", "row", "row", "agents.agent-claude", v: detailKey("agent-claude"),
                vis: detected),
            ctl(route, "agent-codex", "row", "row", "agents.agent-codex", v: detailKey("agent-codex"),
                vis: detected),
            ctl(route, "agent-gemini", "row", "row", "agents.agent-gemini", v: detailKey("agent-gemini"),
                vis: detected),
            ctl(route, "agent-kimi", "row", "row", "agents.agent-kimi", v: detailKey("agent-kimi"),
                vis: detected),
            ctl(route, "agent-other", "row", "row", "agents.agent-other", v: "state.agent.not-detected",
                vis: detected),
            ctl(route, "toggle-agent-claude", "button", "row", "agents.toggle-claude",
                tag: stateVariant("toggle-agent-claude"), vis: detected),
            ctl(route, "toggle-agent-codex", "button", "row", "agents.toggle-codex",
                tag: stateVariant("toggle-agent-codex"), vis: detected),
            ctl(route, "toggle-agent-gemini", "button", "row", "agents.toggle-gemini",
                tag: stateVariant("toggle-agent-gemini"), vis: detected),
            ctl(route, "toggle-agent-kimi", "button", "row", "agents.toggle-kimi",
                tag: stateVariant("toggle-agent-kimi"), vis: detected),
            ctl(route, "rescan-agents", "button", "button", "agents.rescan", vis: !detected),
            ctl(route, "copy-mcp-command", "button", "button", "agents.copy-command",
                tag: stateVariant("copy-mcp-command")),
            ctl(route, "copy-mcp-json", "button", "button", "agents.copy-json", tag: stateVariant("copy-mcp-json")),
            ctl(route, "check-updates", "button", "button", "agents.check-updates"),
        ]
    }
}

struct AgentConnectionsView: View {
    let model: AgentConnectionsModel
    let presenter: PanelPresenter

    var body: some View {
        PanelScaffold(
            route: .agentConnections,
            rootSpec: controls.spec("agent-connections"),
            titleKey: controls.spec("agent-connections").copyKey,
            subtitleKey: "agents.subtitle",
            showBack: true,
            onBack: { presenter.pop() },
            footer: {
                PanelFooterBar(
                    version: model.footerVersion,
                    updateKey: model.updateStateKey,
                    checkSpec: controls.spec("check-updates"),
                    onAction: { await model.handle($0) }
                )
            },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    SegmentGroup {
                        SegmentItem(spec: controls.spec("agents-detected"), isSelected: !model.agents.isEmpty)
                        SegmentItem(spec: controls.spec("agents-none"), isSelected: model.agents.isEmpty)
                    }
                    .accessibilityLabel(Text(LocalizedStringKey("agents.segment.a11y")))
                    .padding(.horizontal, Size.footerGap)
                    .padding(.bottom, Size.headerGap)
                    if model.agents.isEmpty {
                        emptyAgentsCard
                    } else {
                        detectedAgentsSection
                    }
                    mcpSetupSection
                    kimiSection
                    if !model.errorKeys.isEmpty {
                        VStack(alignment: .leading, spacing: Space.xs) {
                            ForEach(model.errorKeys, id: \.self) { key in
                                CopyText(key: key)
                                    .font(.antonTiny)
                                    .foregroundStyle(Color.danger)
                            }
                        }
                        .padding(.horizontal, Size.headerGap)
                        .padding(.top, Space.sm)
                    }
                }
            }
        )
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var emptyAgentsCard: some View {
        CardView {
            VStack(spacing: Space.sm) {
                IconTile(
                    icon: .user,
                    size: Space.xxxl,
                    glyphSize: Space.xl,
                    neutral: true,
                    accentBackground: false
                )
                CopyText(key: "agents.empty.title")
                    .font(.antonRowTitle)
                    .foregroundStyle(Color.antText)
                CopyText(key: "agents.empty.body")
                    .font(.antonRowSub)
                    .foregroundStyle(Color.antSecondaryText)
                SpecButton(spec: controls.spec("rescan-agents"), small: true, icon: .refresh) {
                    Task { await model.handle("rescan-agents") }
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, Space.xl)
            .padding(.horizontal, Space.lg)
        }
        .padding(.horizontal, Size.headerGap)
    }

    private var detectedAgentsSection: some View {
        SectionView("agents.section.detected") {
            CardView {
                VStack(spacing: 0) {
                    agentRow(id: "claude", initials: "CC", tone: .anthropic)
                    RowDivider()
                    agentRow(id: "codex", initials: "CX", tone: .openai)
                    RowDivider()
                    agentRow(id: "gemini", initials: "GM", tone: .google)
                    RowDivider()
                    agentRow(id: "kimi", initials: "KM", tone: .moonshot)
                    RowDivider()
                    otherAgentRow
                }
            }
            .padding(.horizontal, Size.headerGap)
            CopyText(key: "agents.note.restart")
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .padding(.horizontal, Size.headerGap + Space.xs)
                .padding(.top, Space.xs)
        }
    }

    private func agentRow(id: String, initials: String, tone: AgentTone) -> some View {
        let rowSpec = controls.spec("agent-\(id)")
        let toggleSpec = controls.spec("toggle-agent-\(id)")
        let agent = model.agents.first { $0.testID == rowSpec.testID }
        let detailKey = agent?.detailKey ?? "state.agent.not-detected"
        return AgentRowView(
            nameKey: rowSpec.copyKey,
            initials: initials,
            tone: tone,
            detailKey: detailKey,
            identifier: rowSpec.a11y
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                if agent?.isEnabled == true {
                    BadgeView(tone: .ok) {
                        CopyText(key: "panel.agent.badge.enabled")
                    }
                }
                SpecButton(spec: toggleSpec, small: true) {
                    Task { await model.handle(toggleSpec.testID) }
                }
            }
        }
    }

    private var otherAgentRow: some View {
        let row = controls.spec("agent-other")
        return AgentRowView(
            nameKey: row.copyKey,
            initials: "AG",
            tone: .other,
            detailKey: "agents.agent-other.subtitle",
            identifier: row.a11y
        ) {
            BadgeView(tone: .neutral) {
                CopyText(key: "state.agent.not-detected")
            }
        }
    }

    private var mcpSetupSection: some View {
        let command = controls.spec("copy-mcp-command")
        let json = controls.spec("copy-mcp-json")
        return SectionView("agents.section.mcp-setup") {
            CardView {
                VStack(alignment: .leading, spacing: Space.sm) {
                    CopyText(key: "agents.mcp-setup.intro")
                        .font(.antonRowSub)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                    CodeBlockView(
                        text: "Type: stdio\nCommand: \(model.mcpCommand)\nArgs: mcp -s user --surface codex"
                    )
                    CodeBlockView(text: model.mcpBlock)
                    HStack(spacing: Size.footerGap) {
                        SpecButton(spec: command, small: true, icon: .copy) {
                            Task { await model.handle("copy-mcp-command") }
                        }
                        SpecButton(spec: json, small: true, icon: .copy) {
                            Task { await model.handle("copy-mcp-json") }
                        }
                    }
                    if model.errorKeys.contains("agents.copy-error") {
                        CopyText(key: "agents.copy-error")
                            .font(.antonTiny)
                            .foregroundStyle(Color.danger)
                    }
                    CopyText(key: "agents.mcp-setup.note")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(Inset.cardBody)
            }
            .padding(.horizontal, Size.headerGap)
        }
    }

    private var kimiSection: some View {
        SectionView("agents.section.kimi") {
            CardView {
                VStack(alignment: .leading, spacing: Space.sm) {
                    CopyText(key: "agents.kimi.body")
                        .font(.antonRowSub)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                    CodeBlockView(text: "~/.kimi-code/mcp.json\n\(model.kimiConfigBlock)")
                    CopyText(key: "agents.kimi.note")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(Inset.cardBody)
            }
            .padding(.horizontal, Size.headerGap)
        }
    }
}
