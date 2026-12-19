//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

@MainActor
@Observable
final class DashboardModel {
    private let client: UDSClient
    private(set) var isVisible = false
    private(set) var snapshot: StatusSnapshot?
    private(set) var statusError: AdminError?
    private(set) var actionError: AdminError?
    private(set) var safariMCPEnabled = false
    private(set) var safariAutomationKey = CopyKeys.stateSafariAutomationNotVerified
    private(set) var isCheckingAutomation = false
    private(set) var restartPending = false

    init(client: UDSClient) {
        self.client = client
    }

    var desktopAccess: DesktopAccessState {
        snapshot?.desktopAccess ?? .unknown
    }

    var agentRows: [AgentRowState] {
        snapshot?.agents ?? []
    }

    var emptyAgentsKey: String? {
        snapshot?.agents?.isEmpty == true ? CopyKeys.panelEmptyAgents : nil
    }

    var securityLineKey: String {
        CopyKeys.panelSecurityLine
    }

    var runtimeVersion: String? {
        snapshot?.runtimeVersion
    }

    func panelDidOpen() async {
        isVisible = true
        await refreshStatus()
        await loadSafariMCP()
    }

    func panelDidHide() {
        isVisible = false
    }

    func close() async {
        await client.close()
    }

    func refreshStatus() async {
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "status.get", args: nil)
            guard let value = reply.value else {
                statusError = .unexpected(code: "malformed_reply")
                return
            }
            snapshot = StatusSnapshot(json: value)
            statusError = nil
        } catch {
            statusError = error
        }
    }

    func handle(_ testID: String) async {
        switch testID {
        case "toggle-computer-apps":
            await toggleDesktopAccess()
        case "check-updates":
            await checkUpdates()
        case "toggle-safari-mcp":
            await toggleSafariMCP()
        case "check-safari-automation":
            await checkSafariAutomation()
        default:
            break
        }
    }

    func toggleDesktopAccess() async {
        let target = !(desktopAccess == .on)
        do {
            _ = try await client.admin(op: "desktop_access.set", args: ["enabled": .bool(target)])
            actionError = nil
            await refreshStatus()
        } catch {
            actionError = error
        }
    }

    func checkUpdates() async {
        do {
            _ = try await client.admin(op: "update.check", args: nil)
            actionError = nil
            await refreshStatus()
        } catch {
            actionError = error
        }
    }

    func toggleSafariMCP() async {
        let target = !safariMCPEnabled
        do {
            _ = try await client.admin(op: "mcp.safari.set", args: ["enabled": .bool(target)])
            _ = try await client.admin(op: "mcp.safari.enable", args: ["enabled": .bool(target)])
            safariMCPEnabled = target
            actionError = nil
            await refreshStatus()
        } catch {
            if error == .safariRestartRequired {
                safariMCPEnabled = target
                restartPending = true
            }
            actionError = error
        }
    }

    func checkSafariAutomation() async {
        isCheckingAutomation = true
        safariAutomationKey = CopyKeys.stateSafariAutomationChecking
        defer { isCheckingAutomation = false }
        do {
            let reply = try await client.admin(op: "mcp.safari.check", args: nil)
            safariAutomationKey = Self.automationKey(reply.value?["state"]?.string)
        } catch {
            safariAutomationKey = CopyKeys.stateSafariAutomationNotVerified
            actionError = error
        }
    }

    private func loadSafariMCP() async {
        do {
            let reply = try await client.admin(op: "mcp.safari.get", args: nil)
            if let enabled = reply.value?["enabled"]?.bool {
                safariMCPEnabled = enabled
            }
        } catch {
            safariMCPEnabled = false
        }
    }

    private static func automationKey(_ state: String?) -> String {
        switch state {
        case "enabled": return CopyKeys.stateSafariAutomationEnabled
        case "disabled": return CopyKeys.stateSafariAutomationDisabled
        case "unknown": return CopyKeys.stateSafariAutomationUnknown
        default: return CopyKeys.stateSafariAutomationNotVerified
        }
    }

    var controls: [ControlSpec] {
        let route = Route.dashboard
        let activeAgents = agentRows
        func agentRow(_ testID: String) -> AgentRowState? {
            activeAgents.first { $0.testID == testID }
        }
        return [
            ControlSpec(
                route: route, testID: "panel-dashboard", role: "group", kind: "panel",
                copyKey: CopyKeys.panelDashboard
            ),
            ControlSpec(
                route: route, testID: "security-line", role: "status", kind: "text",
                copyKey: CopyKeys.panelSecurityLine
            ),
            ControlSpec(route: route, testID: "toggle-computer-apps", role: "switch", kind: "switch",
                        copyKey: CopyKeys.panelComputerApps, isOn: desktopAccess.isOn),
            ControlSpec(route: route, testID: "open-computer-apps", role: "link", kind: "link",
                        copyKey: CopyKeys.panelOpenComputerApps),
            ControlSpec(route: route, testID: "toggle-browser-connection", role: "status", kind: "badge",
                        copyKey: CopyKeys.panelBrowserConnection, valueKey: CopyKeys.stateConnectionNotSetUp),
            ControlSpec(route: route, testID: "open-browser-bridge", role: "link", kind: "link",
                        copyKey: CopyKeys.panelOpenBrowserBridge),
            ControlSpec(route: route, testID: "toggle-safari-mcp", role: "switch", kind: "switch",
                        copyKey: CopyKeys.panelSafariMcp, isEnabled: !isCheckingAutomation, isOn: safariMCPEnabled),
            ControlSpec(route: route, testID: "safari-mcp-status", role: "status", kind: "text",
                        copyKey: CopyKeys.panelSafariMcpStatus, valueVariant: safariMCPEnabled ? 1 : 0),
            ControlSpec(route: route, testID: "safari-automation-status", role: "status", kind: "badge",
                        copyKey: CopyKeys.panelSafariAutomation, valueKey: safariAutomationKey),
            ControlSpec(route: route, testID: "check-safari-automation", role: "button", kind: "button",
                        copyKey: CopyKeys.panelCheckSafariAutomation, isEnabled: !isCheckingAutomation),
            ControlSpec(route: route, testID: "agent-claude", role: "row", kind: "row",
                        copyKey: CopyKeys.panelAgentClaude,
                        valueKey: agentRow("agent-claude")?.detailKey ?? CopyKeys.stateAgentNotDetected),
            ControlSpec(route: route, testID: "toggle-agent-claude", role: "button", kind: "row",
                        copyKey: CopyKeys.panelToggleClaude),
            ControlSpec(route: route, testID: "agent-codex", role: "row", kind: "row",
                        copyKey: CopyKeys.panelAgentCodex,
                        valueKey: agentRow("agent-codex")?.detailKey ?? CopyKeys.stateAgentNotDetected),
            ControlSpec(route: route, testID: "toggle-agent-codex", role: "button", kind: "row",
                        copyKey: CopyKeys.panelToggleCodex),
            ControlSpec(route: route, testID: "agent-gemini", role: "row", kind: "row",
                        copyKey: CopyKeys.panelAgentGemini,
                        valueKey: agentRow("agent-gemini")?.detailKey ?? CopyKeys.stateAgentNotDetected),
            ControlSpec(route: route, testID: "toggle-agent-gemini", role: "button", kind: "row",
                        copyKey: CopyKeys.panelToggleGemini),
            ControlSpec(route: route, testID: "agent-kimi", role: "row", kind: "row",
                        copyKey: CopyKeys.panelAgentKimi,
                        valueKey: agentRow("agent-kimi")?.detailKey ?? CopyKeys.stateAgentNotDetected),
            ControlSpec(route: route, testID: "toggle-agent-kimi", role: "button", kind: "row",
                        copyKey: CopyKeys.panelToggleKimi),
            ControlSpec(route: route, testID: "open-agent-connections", role: "link", kind: "link",
                        copyKey: CopyKeys.panelOpenAgentConnections),
            ControlSpec(route: route, testID: "restart-safari-dialog", role: "dialog", kind: "dialog",
                        copyKey: CopyKeys.panelRestartSafariDialog, isVisible: restartPending),
            ControlSpec(route: route, testID: "dismiss-restart-safari", role: "button", kind: "button",
                        copyKey: CopyKeys.panelDismissRestartSafari, isVisible: restartPending),
            ControlSpec(route: route, testID: "check-safari-restart", role: "button", kind: "button",
                        copyKey: CopyKeys.panelCheckSafariRestart, isVisible: restartPending),
            ControlSpec(route: route, testID: "open-safari", role: "button", kind: "button",
                        copyKey: CopyKeys.panelOpenSafari, isVisible: restartPending),
            ControlSpec(route: route, testID: "grant-permissions", role: "button", kind: "button",
                        copyKey: CopyKeys.panelGrantPermissions),
            ControlSpec(route: route, testID: "open-settings", role: "button", kind: "icon-button",
                        copyKey: CopyKeys.panelOpenSettings),
            ControlSpec(route: route, testID: "check-updates", role: "button", kind: "button",
                        copyKey: CopyKeys.panelCheckUpdates, isEnabled: !isCheckingAutomation),
        ]
    }
}
