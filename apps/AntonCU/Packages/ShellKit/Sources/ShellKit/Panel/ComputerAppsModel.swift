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

    var warningKey: String {
        CopyKeys.computerAppsWarning
    }

    var securityLineKey: String {
        CopyKeys.computerAppsSecurityLine
    }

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
            TextSpec(CopyKeys.computerAppsWarning),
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
        let route = Route.computerApps
        let access = desktopAccess.isOn
        return [
            ControlSpec(route: route, testID: "computer-apps", role: "group", kind: "panel",
                        copyKey: CopyKeys.computerAppsTitle),
            ControlSpec(route: route, testID: "toggle-desktop-access", role: "switch", kind: "switch",
                        copyKey: CopyKeys.computerAppsDesktopAccess, isOn: access),
            ControlSpec(route: route, testID: "permission-accessibility", role: "status", kind: "status-row",
                        copyKey: CopyKeys.computerAppsPermissionAccessibility,
                        valueKey: permissions.accessibility.copyKey),
            ControlSpec(route: route, testID: "open-accessibility-settings", role: "button", kind: "button",
                        copyKey: CopyKeys.computerAppsOpenAccessibility),
            ControlSpec(route: route, testID: "permission-screen-recording", role: "status", kind: "status-row",
                        copyKey: CopyKeys.computerAppsPermissionScreenRecording,
                        valueKey: permissions.screenRecording.copyKey),
            ControlSpec(route: route, testID: "open-screen-recording-settings", role: "button", kind: "button",
                        copyKey: CopyKeys.computerAppsOpenScreenRecording),
            ControlSpec(route: route, testID: "permission-input-monitoring", role: "status", kind: "status-row",
                        copyKey: CopyKeys.computerAppsPermissionInputMonitoring,
                        valueKey: permissions.inputMonitoring.copyKey),
            ControlSpec(route: route, testID: "permission-full-disk-access", role: "status", kind: "status-row",
                        copyKey: CopyKeys.computerAppsPermissionFullDiskAccess,
                        valueKey: permissions.fullDiskAccess.copyKey),
            ControlSpec(route: route, testID: "open-full-disk-access-settings", role: "button", kind: "button",
                        copyKey: CopyKeys.computerAppsOpenFullDiskAccess),
            ControlSpec(route: route, testID: "security-line", role: "status", kind: "text",
                        copyKey: CopyKeys.computerAppsSecurityLine),
            ControlSpec(route: route, testID: "check-updates", role: "button", kind: "button",
                        copyKey: CopyKeys.computerAppsCheckUpdates),
        ]
    }
}
