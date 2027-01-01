//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

@MainActor
@Observable
// swiftlint:disable:next type_body_length
final class DashboardModel {
    private let client: UDSClient
    private let safariLaunchDate: () -> Date?
    private let openSafari: () -> Void
    private let quit: @MainActor () -> Void
    private let announce: @MainActor (String) -> Void
    private let bundleURL: URL
    private let copy: (String) -> Bool
    private(set) var launchAgentStatus: AgentRegistrationStatus?
    private(set) var isVisible = false
    private(set) var snapshot: StatusSnapshot?
    private(set) var statusError: AdminError?
    private(set) var actionError: AdminError?
    private(set) var safariMCPEnabled = false
    private(set) var safariAutomationKey = "state.safari-automation.not-verified"
    private(set) var isCheckingAutomation = false
    private(set) var safariSetupOpen = false
    private(set) var restartPending = false
    private(set) var safariLaunchBaseline: Date?
    private(set) var updateState: UpdateBadgeState = .upToDate
    private(set) var copyStates: [String: CopyOutcome] = [:]

    static let footerVersionKey = "common.footer.version"
    static let safariDriverEnableCommand = "/usr/bin/safaridriver --enable"

    init(
        client: UDSClient,
        bundleURL: URL = Bundle.main.bundleURL,
        copy: @escaping (String) -> Bool = PasteboardWriter.copy,
        safariLaunchDate: @escaping () -> Date? = HostActions.safariLaunchDate,
        openSafari: @escaping () -> Void = HostActions.openSafari,
        quit: @escaping @MainActor () -> Void = HostActions.quit,
        announce: @escaping @MainActor (String) -> Void = { AccessibilityAnnouncement.post($0) }
    ) {
        self.client = client
        self.bundleURL = bundleURL
        self.copy = copy
        self.safariLaunchDate = safariLaunchDate
        self.openSafari = openSafari
        self.quit = quit
        self.announce = announce
    }

    var launchAgentNoticeKey: String? {
        guard let launchAgentStatus else { return nil }
        return AgentLaunchNotice.copyKey(for: launchAgentStatus)
    }

    func setLaunchAgentStatus(_ status: AgentRegistrationStatus) {
        launchAgentStatus = status
    }

    var desktopAccess: DesktopAccessState {
        snapshot?.desktopAccess ?? .unknown
    }

    let permissionSummaryKey = "panel.permissions.summary"

    /// Variant index of `panel.permissions.summary` for the live `status.get` permissions.
    /// 0 both granted, 1 Screen Recording missing, 2 Accessibility missing, 3 both missing,
    /// 4 checking before the reply, 5 unavailable or unknown values.
    var showsPermissionsSection: Bool {
        guard let snapshot else { return true }
        return !snapshot.permissions.requiredGranted
    }

    var permissionSummaryVariant: Int {
        guard let snapshot else {
            return statusError == nil ? 4 : 5
        }
        let accessibility = snapshot.permissions.accessibility
        let screenRecording = snapshot.permissions.screenRecording
        guard accessibility != .unknown, screenRecording != .unknown else { return 5 }
        if accessibility == .granted, screenRecording == .granted {
            return 0
        }
        if accessibility == .granted {
            return 1
        }
        if screenRecording == .granted {
            return 2
        }
        return 3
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

    var updateStateKey: String {
        updateState.copyKey
    }

    var footerKeys: [String] {
        [Self.footerVersionKey, updateStateKey]
    }

    var footerVersion: String {
        LocalizedCopy.footerVersion(runtime: snapshot?.runtimeVersion)
    }

    private var mcpBlock: String {
        #"{"command":"\#(bundleURL.appendingPathComponent("Contents/MacOS/anton-cu").path)","args":["mcp"]}"#
    }

    var errorKeys: [String] {
        [statusError?.copyKey, actionError?.copyKey].compactMap { $0 }
    }

    func panelDidOpen() async {
        isVisible = true
        announceLaunchAgentNotice()
        await refreshStatus()
        guard isVisible else { return }
        await loadSafariMCP()
    }

    private func announceLaunchAgentNotice() {
        guard let status = launchAgentStatus, let message = AgentLaunchNotice.message(for: status) else {
            return
        }
        announce(message)
    }

    func panelDidHide() {
        isVisible = false
    }

    func refreshStatus() async {
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "status.get", args: nil)
            guard isVisible else { return }
            guard let value = reply.value else {
                statusError = .unexpected(code: "malformed_reply")
                return
            }
            snapshot = StatusSnapshot(json: value)
            statusError = nil
        } catch {
            guard isVisible else { return }
            statusError = error
        }
    }

    func handle(_ testID: String) async {
        if handleSafariAction(testID) {
            return
        }
        switch testID {
        case "toggle-computer-apps":
            await toggleDesktopAccess()
        case "check-updates":
            await checkUpdates()
        case "toggle-safari-mcp":
            await toggleSafariMCP()
        case "check-safari-automation":
            await checkSafariAutomation()
        case "quit":
            quit()
        case "toggle-agent-claude", "toggle-agent-codex", "toggle-agent-gemini", "toggle-agent-kimi":
            copySetup(testID)
        default:
            break
        }
    }

    private func handleSafariAction(_ testID: String) -> Bool {
        switch testID {
        case "open-safari-setup":
            safariSetupOpen = true
        case "close-safari-setup":
            safariSetupOpen = false
        case "safari-setup-done":
            finishSafariSetup()
        case "open-safari-settings", "open-safari":
            openSafari()
        case "copy-safaridriver-enable":
            copySafariDriverEnable()
        case "dismiss-restart-safari":
            dismissRestart()
        case "check-safari-restart":
            checkSafariRestart()
        default:
            return false
        }
        return true
    }

    private func copySetup(_ testID: String) {
        let result = copy(mcpBlock)
        copyStates[testID] = result ? .copied : .error
        let key = controls.first { $0.testID == testID }?.copyKey ?? "panel.toggle-claude"
        announce(LocalizedCopy.variantValue(for: key, variant: result ? 1 : 2))
    }

    private func copyVariant(_ testID: String) -> Int {
        switch copyStates[testID] ?? .idle {
        case .idle: 0
        case .copied: 1
        case .error: 2
        }
    }

    private func copySafariDriverEnable() {
        let result = copy(Self.safariDriverEnableCommand)
        copyStates["copy-safaridriver-enable"] = result ? .copied : .error
        announce(LocalizedCopy.variantValue(for: "panel.copy-safaridriver-enable", variant: result ? 1 : 2))
    }

    private func finishSafariSetup() {
        safariSetupOpen = false
        restartPending = true
        safariLaunchBaseline = safariLaunchDate()
    }

    func dismissRestart() {
        restartPending = false
        safariLaunchBaseline = nil
        actionError = nil
    }

    func checkSafariRestart() {
        safariLaunchBaseline = safariLaunchDate()
        restartPending = false
        safariAutomationKey = "state.safari-automation.not-verified"
        actionError = nil
    }

    func toggleDesktopAccess() async {
        guard isVisible else { return }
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
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "update.check", args: nil)
            if let state = UpdateBadgeState(serviceState: reply.value?["state"]?.string) {
                updateState = state
            }
            actionError = nil
            await refreshStatus()
        } catch {
            updateState = .failed
            actionError = error
        }
    }

    func toggleSafariMCP() async {
        guard isVisible else { return }
        let target = !safariMCPEnabled
        do {
            _ = try await client.admin(op: "mcp.safari.set", args: ["enabled": .bool(target)])
            safariMCPEnabled = target
            actionError = nil
            if target, safariAutomationKey != "state.safari-automation.enabled" {
                safariSetupOpen = true
            }
            await refreshStatus()
        } catch {
            actionError = error
        }
    }

    func checkSafariAutomation() async {
        guard isVisible, !restartPending else { return }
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
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "mcp.safari.get", args: nil)
            guard isVisible else { return }
            if let enabled = reply.value?["enabled"]?.bool {
                safariMCPEnabled = enabled
            }
        } catch {
            guard isVisible else { return }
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
        let route = Route.dashboard
        let active = agentRows
        func detail(_ id: String) -> String {
            active.first { $0.testID == id }?.detailKey ?? "state.agent.not-detected"
        }
        return [
            ctl(route, "panel-dashboard", "group", "panel", "panel.dashboard"),
            ctl(route, "security-line", "status", "text", "panel.security-line"),
            ctl(route, "toggle-computer-apps", "switch", "switch", "panel.computer-apps", on: desktopAccess.isOn),
            ctl(route, "open-computer-apps", "link", "link", "panel.open-computer-apps"),
            ctl(route, "toggle-browser-connection", "status", "badge", "panel.browser-connection",
                v: "state.connection.not-set-up"),
            ctl(route, "open-browser-bridge", "link", "link", "panel.open-browser-bridge"),
            ctl(route, "toggle-safari-mcp", "switch", "switch", "panel.safari-mcp", en: !isCheckingAutomation,
                on: safariMCPEnabled),
            ctl(route, "safari-mcp-status", "status", "text", "panel.safari-mcp-status",
                tag: safariMCPEnabled ? 1 : 0, a11yLabel: "panel.safari-mcp-status.a11y"),
            ctl(route, "safari-automation-status", "status", "badge", "panel.safari-automation",
                v: safariAutomationKey),
            ctl(route, "check-safari-automation", "button", "button", "panel.check-safari-automation",
                tag: isCheckingAutomation ? 1 : 0, en: !isCheckingAutomation && !restartPending),
            ctl(route, "open-safari-setup", "button", "button", "panel.open-safari-setup"),
            ctl(route, "safari-setup-dialog", "dialog", "dialog", "panel.safari-setup-dialog",
                vis: safariSetupOpen),
            ctl(route, "close-safari-setup", "button", "button", "panel.close-safari-setup",
                vis: safariSetupOpen),
            ctl(route, "safari-setup-done", "button", "button", "panel.safari-setup-done",
                vis: safariSetupOpen),
            ctl(route, "safari-automation-steps", "list", "list", "panel.safari-automation-steps",
                vis: safariSetupOpen),
            ctl(route, "open-safari-settings", "button", "button", "panel.open-safari-settings",
                vis: safariSetupOpen),
            ctl(route, "safari-driver-optional", "status", "text", "panel.safari-driver-optional",
                vis: safariSetupOpen),
            ctl(route, "copy-safaridriver-enable", "button", "button", "panel.copy-safaridriver-enable",
                tag: copyStates["copy-safaridriver-enable"] == .copied ? 1 : 0, vis: safariSetupOpen),
            ctl(route, "agent-claude", "row", "row", "panel.agent-claude", v: detail("agent-claude")),
            ctl(route, "toggle-agent-claude", "button", "row", "panel.toggle-claude",
                tag: copyVariant("toggle-agent-claude")),
            ctl(route, "agent-codex", "row", "row", "panel.agent-codex", v: detail("agent-codex")),
            ctl(route, "toggle-agent-codex", "button", "row", "panel.toggle-codex",
                tag: copyVariant("toggle-agent-codex")),
            ctl(route, "agent-gemini", "row", "row", "panel.agent-gemini", v: detail("agent-gemini")),
            ctl(route, "toggle-agent-gemini", "button", "row", "panel.toggle-gemini",
                tag: copyVariant("toggle-agent-gemini")),
            ctl(route, "agent-kimi", "row", "row", "panel.agent-kimi", v: detail("agent-kimi")),
            ctl(route, "toggle-agent-kimi", "button", "row", "panel.toggle-kimi",
                tag: copyVariant("toggle-agent-kimi")),
            ctl(route, "open-agent-connections", "link", "link", "panel.open-agent-connections"),
            ctl(route, "restart-safari-dialog", "dialog", "dialog", "panel.restart-safari-dialog", vis: restartPending),
            ctl(route, "dismiss-restart-safari", "button", "button", "panel.dismiss-restart-safari",
                vis: restartPending),
            ctl(route, "check-safari-restart", "button", "button", "panel.check-safari-restart", vis: restartPending),
            ctl(route, "open-safari", "button", "button", "panel.open-safari", vis: restartPending),
            ctl(route, "grant-permissions", "button", "button", "panel.grant-permissions",
                vis: showsPermissionsSection),
            ctl(route, "open-settings", "button", "icon-button", "panel.open-settings"),
            ctl(route, "check-updates", "button", "button", "panel.check-updates",
                v: updateStateKey),
            ctl(route, "quit", "button", "button", "panel.quit", a11yLabel: "panel.quit"),
        ]
    }
}
