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
    private(set) var safariAutomationKey = "state.safari-automation.not-verified"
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
        snapshot?.agents?.isEmpty == true ? "panel.empty.agents" : nil
    }

    let securityLineKey = "panel.security-line"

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
        safariAutomationKey = "state.safari-automation.checking"
        defer { isCheckingAutomation = false }
        do {
            let reply = try await client.admin(op: "mcp.safari.check", args: nil)
            safariAutomationKey = Self.automationKey(reply.value?["state"]?.string)
        } catch {
            safariAutomationKey = "state.safari-automation.not-verified"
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
        case "enabled": return "state.safari-automation.enabled"
        case "disabled": return "state.safari-automation.disabled"
        case "unknown": return "state.safari-automation.unknown"
        default: return "state.safari-automation.not-verified"
        }
    }

    var controls: [ControlSpec] {
        let r = Route.dashboard
        let active = agentRows
        func detail(_ id: String) -> String {
            active.first { $0.testID == id }?.detailKey ?? "state.agent.not-detected"
        }
        return [
            ctl(r, "panel-dashboard", "group", "panel", "panel.dashboard"),
            ctl(r, "security-line", "status", "text", "panel.security-line"),
            ctl(r, "toggle-computer-apps", "switch", "switch", "panel.computer-apps", on: desktopAccess.isOn),
            ctl(r, "open-computer-apps", "link", "link", "panel.open-computer-apps"),
            ctl(r, "toggle-browser-connection", "status", "badge", "panel.browser-connection",
                v: "state.connection.not-set-up"),
            ctl(r, "open-browser-bridge", "link", "link", "panel.open-browser-bridge"),
            ctl(r, "toggle-safari-mcp", "switch", "switch", "panel.safari-mcp", en: !isCheckingAutomation,
                on: safariMCPEnabled),
            ctl(r, "safari-mcp-status", "status", "text", "panel.safari-mcp-status", tag: safariMCPEnabled ? 1 : 0),
            ctl(r, "safari-automation-status", "status", "badge", "panel.safari-automation", v: safariAutomationKey),
            ctl(r, "check-safari-automation", "button", "button", "panel.check-safari-automation",
                en: !isCheckingAutomation),
            ctl(r, "agent-claude", "row", "row", "panel.agent-claude", v: detail("agent-claude")),
            ctl(r, "toggle-agent-claude", "button", "row", "panel.toggle-claude"),
            ctl(r, "agent-codex", "row", "row", "panel.agent-codex", v: detail("agent-codex")),
            ctl(r, "toggle-agent-codex", "button", "row", "panel.toggle-codex"),
            ctl(r, "agent-gemini", "row", "row", "panel.agent-gemini", v: detail("agent-gemini")),
            ctl(r, "toggle-agent-gemini", "button", "row", "panel.toggle-gemini"),
            ctl(r, "agent-kimi", "row", "row", "panel.agent-kimi", v: detail("agent-kimi")),
            ctl(r, "toggle-agent-kimi", "button", "row", "panel.toggle-kimi"),
            ctl(r, "open-agent-connections", "link", "link", "panel.open-agent-connections"),
            ctl(r, "restart-safari-dialog", "dialog", "dialog", "panel.restart-safari-dialog", vis: restartPending),
            ctl(r, "dismiss-restart-safari", "button", "button", "panel.dismiss-restart-safari", vis: restartPending),
            ctl(r, "check-safari-restart", "button", "button", "panel.check-safari-restart", vis: restartPending),
            ctl(r, "open-safari", "button", "button", "panel.open-safari", vis: restartPending),
            ctl(r, "grant-permissions", "button", "button", "panel.grant-permissions"),
            ctl(r, "open-settings", "button", "icon-button", "panel.open-settings"),
            ctl(r, "check-updates", "button", "button", "panel.check-updates"),
        ]
    }
}
