//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

@MainActor
@Observable
final class ComputerAppsModel {
    private let client: UDSClient
    private(set) var isVisible = false
    private(set) var snapshot: StatusSnapshot?
    private(set) var statusError: AdminError?
    private(set) var writeError: AdminError?
    private(set) var openError: AdminError?

    init(client: UDSClient) {
        self.client = client
    }

    var permissions: PermissionSnapshot {
        snapshot?.permissions ?? PermissionSnapshot()
    }

    var desktopAccess: DesktopAccessState {
        snapshot?.desktopAccess ?? .unknown
    }

    var runtimeVersion: String? {
        snapshot?.runtimeVersion
    }

    var updateStateKey: String {
        "state.update.up-to-date"
    }

    var footerVersion: String {
        LocalizedCopy.footerVersion(runtime: snapshot?.runtimeVersion)
    }

    let warningKey = "computer-apps.warning.desktop-access"
    let securityLineKey = "computer-apps.security-line"

    var errorKeys: [String] {
        [statusError?.copyKey, writeError?.copyKey, openError?.copyKey].compactMap { $0 }
    }

    func panelDidOpen() async {
        isVisible = true
        await refreshStatus()
    }

    func panelDidHide() {
        isVisible = false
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
        case "toggle-desktop-access":
            await toggleDesktopAccess()
        case "check-updates":
            _ = try? await client.admin(op: "update.check", args: nil)
            await refreshStatus()
        default:
            break
        }
    }

    func toggleDesktopAccess() async {
        guard isVisible else { return }
        let target = !(desktopAccess == .on)
        do {
            _ = try await client.admin(op: "desktop_access.set", args: ["enabled": .bool(target)])
            writeError = nil
            await refreshStatus()
        } catch {
            writeError = error
        }
    }

    func accessibilityGuidePane() async -> GuidePane? {
        do {
            let reply = try await client.admin(op: "permissions.guide", args: ["kind": .string("accessibility")])
            switch GuideReply.parse(reply.value) {
            case let .success(guide):
                openError = nil
                return guide.pane
            case let .failure(error):
                openError = error
                return nil
            }
        } catch {
            openError = error
            return nil
        }
    }

    var texts: [TextSpec] {
        specs("""
        computer-apps.subtitle computer-apps.desktop-access.subtitle computer-apps.warning.desktop-access
        computer-apps.section.permissions computer-apps.permission.accessibility.subtitle
        computer-apps.permission.screen-recording.subtitle computer-apps.permission.input-monitoring.subtitle
        computer-apps.permission.full-disk-access.subtitle computer-apps.note.full-disk-access
        computer-apps.section.capabilities computer-apps.capability.observation
        computer-apps.capability.observation.subtitle computer-apps.capability.input
        computer-apps.capability.input.subtitle computer-apps.capability.screenshots
        computer-apps.capability.screenshots.subtitle computer-apps.capability.recording
        computer-apps.capability.recording.subtitle
        """, errorKeys)
    }

    var controls: [ControlSpec] {
        let route = Route.computerApps
        let perms = permissions
        return [
            ctl(route, "computer-apps", "group", "panel", "computer-apps.title"),
            ctl(route, "toggle-desktop-access", "switch", "switch", "computer-apps.desktop-access",
                on: desktopAccess.isOn),
            ctl(route, "permission-accessibility", "status", "status-row",
                "computer-apps.permission-accessibility", v: perms.accessibility.copyKey),
            ctl(route, "open-accessibility-settings", "button", "button", "computer-apps.open-accessibility"),
            ctl(route, "permission-screen-recording", "status", "status-row",
                "computer-apps.permission-screen-recording", v: perms.screenRecording.copyKey),
            ctl(route, "open-screen-recording-settings", "button", "button", "computer-apps.open-screen-recording"),
            ctl(route, "permission-input-monitoring", "status", "status-row",
                "computer-apps.permission-input-monitoring", v: perms.inputMonitoring.copyKey),
            ctl(route, "permission-full-disk-access", "status", "status-row",
                "computer-apps.permission-full-disk-access", v: perms.fullDiskAccess.copyKey),
            ctl(route, "open-full-disk-access-settings", "button", "button", "computer-apps.open-full-disk-access"),
            ctl(route, "security-line", "status", "text", "computer-apps.security-line"),
            ctl(route, "check-updates", "button", "button", "computer-apps.check-updates"),
        ]
    }
}
