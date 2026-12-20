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

    init(client: UDSClient) {
        self.client = client
    }

    var permissions: PermissionSnapshot {
        snapshot?.permissions ?? PermissionSnapshot()
    }

    var desktopAccess: DesktopAccessState {
        snapshot?.desktopAccess ?? .unknown
    }

    let warningKey = "computer-apps.warning.desktop-access"
    let securityLineKey = "computer-apps.security-line"

    func panelDidOpen() async {
        isVisible = true
        await refreshStatus()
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
        if testID == "toggle-desktop-access" {
            await toggleDesktopAccess()
        }
    }

    func toggleDesktopAccess() async {
        let target = !(desktopAccess == .on)
        do {
            _ = try await client.admin(op: "desktop_access.set", args: ["enabled": .bool(target)])
            writeError = nil
            await refreshStatus()
        } catch {
            writeError = error
        }
    }

    var texts: [TextSpec] {
        [
            TextSpec("computer-apps.subtitle"),
            TextSpec("computer-apps.desktop-access.subtitle"),
            TextSpec("computer-apps.warning.desktop-access"),
            TextSpec("computer-apps.section.permissions"),
            TextSpec("computer-apps.permission.accessibility.subtitle"),
            TextSpec("computer-apps.permission.screen-recording.subtitle"),
            TextSpec("computer-apps.permission.input-monitoring.subtitle"),
            TextSpec("computer-apps.permission.full-disk-access.subtitle"),
            TextSpec("computer-apps.note.full-disk-access"),
            TextSpec("computer-apps.section.capabilities"),
            TextSpec("computer-apps.capability.observation"),
            TextSpec("computer-apps.capability.observation.subtitle"),
            TextSpec("computer-apps.capability.input"),
            TextSpec("computer-apps.capability.input.subtitle"),
            TextSpec("computer-apps.capability.screenshots"),
            TextSpec("computer-apps.capability.screenshots.subtitle"),
            TextSpec("computer-apps.capability.recording"),
            TextSpec("computer-apps.capability.recording.subtitle"),
        ]
    }

    var controls: [ControlSpec] {
        let r = Route.computerApps
        let p = permissions
        return [
            ctl(r, "computer-apps", "group", "panel", "computer-apps.title"),
            ctl(r, "toggle-desktop-access", "switch", "switch", "computer-apps.desktop-access", on: desktopAccess.isOn),
            ctl(r, "permission-accessibility", "status", "status-row",
                "computer-apps.permission-accessibility", v: p.accessibility.copyKey),
            ctl(r, "open-accessibility-settings", "button", "button", "computer-apps.open-accessibility"),
            ctl(r, "permission-screen-recording", "status", "status-row",
                "computer-apps.permission-screen-recording", v: p.screenRecording.copyKey),
            ctl(r, "open-screen-recording-settings", "button", "button", "computer-apps.open-screen-recording"),
            ctl(r, "permission-input-monitoring", "status", "status-row",
                "computer-apps.permission-input-monitoring", v: p.inputMonitoring.copyKey),
            ctl(r, "permission-full-disk-access", "status", "status-row",
                "computer-apps.permission-full-disk-access", v: p.fullDiskAccess.copyKey),
            ctl(r, "open-full-disk-access-settings", "button", "button", "computer-apps.open-full-disk-access"),
            ctl(r, "security-line", "status", "text", "computer-apps.security-line"),
            ctl(r, "check-updates", "button", "button", "computer-apps.check-updates"),
        ]
    }
}
