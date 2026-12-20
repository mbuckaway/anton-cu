//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

@MainActor
@Observable
final class SecurityModel {
    private let client: UDSClient
    private(set) var isVisible = false
    private(set) var permissions = PermissionSnapshot()
    private(set) var statusError: AdminError?

    init(client: UDSClient) {
        self.client = client
    }

    func panelDidOpen() async {
        isVisible = true
        await refresh()
    }

    func panelDidHide() {
        isVisible = false
    }

    func refresh() async {
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "status.get", args: nil)
            if let value = reply.value {
                permissions = StatusSnapshot(json: value).permissions
            }
            statusError = nil
        } catch {
            statusError = error
        }
    }

    var texts: [TextSpec] {
        specs("""
        security.subtitle security.proposal.note security.section.posture security.all-local.title
        security.all-local.body security.section.permissions security.permission.accessibility.subtitle
        security.permission.screen-recording.subtitle
        security.permission.input-monitoring.subtitle security.permission.full-disk-access.subtitle
        security.section.bridge security.bridge.not-built security.badge.yes
        """, statusError.map { [$0.copyKey] } ?? [])
    }

    var controls: [ControlSpec] {
        let route = Route.securityLocalOnly
        return [
            ctl(route, "security-local-only", "group", "panel", "security.title"),
            ctl(route, "security-row-telemetry", "status", "status-row", "security.telemetry"),
            ctl(route, "security-row-cloud", "status", "status-row", "security.cloud"),
            ctl(route, "security-row-loopback", "status", "status-row", "security.loopback"),
            ctl(route, "security-row-remote", "status", "status-row", "security.remote"),
            ctl(route, "security-row-recording", "status", "status-row", "security.recording"),
            ctl(route, "permission-accessibility", "status", "status-row", "security.permission-accessibility",
                v: permissions.accessibility.copyKey),
            ctl(route, "permission-screen-recording", "status", "status-row", "security.permission-screen-recording",
                v: permissions.screenRecording.copyKey),
            ctl(route, "permission-input-monitoring", "status", "status-row", "security.permission-input-monitoring",
                v: permissions.inputMonitoring.copyKey),
            ctl(route, "permission-full-disk-access", "status", "status-row",
                "security.permission-full-disk-access", v: permissions.fullDiskAccess.copyKey),
            ctl(route, "bridge-loopback", "status", "status-row", "security.bridge-loopback"),
            ctl(route, "bridge-token", "status", "status-row", "security.bridge-token"),
            ctl(route, "bridge-cloud", "status", "status-row", "security.bridge-cloud"),
        ]
    }
}

struct SecurityView: View {
    let model: SecurityModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { _ in }
            .frame(width: Route.securityLocalOnly.width, height: Route.securityLocalOnly.height, alignment: .topLeading)
            .task { await model.panelDidOpen() }
            .onDisappear { model.panelDidHide() }
    }
}
