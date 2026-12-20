//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

@MainActor
@Observable
final class SecurityModel {
    private let client: UDSClient
    private(set) var permissions = PermissionSnapshot()

    init(client: UDSClient) {
        self.client = client
    }

    func panelDidOpen() async {
        await refresh()
    }

    func close() async {
        await client.close()
    }

    func refresh() async {
        do {
            let reply = try await client.admin(op: "status.get", args: nil)
            if let value = reply.value {
                permissions = StatusSnapshot(json: value).permissions
            }
        } catch {
            permissions = PermissionSnapshot()
        }
    }

    var texts: [TextSpec] {
        [
            "security.subtitle", "security.proposal.note", "security.section.posture",
            "security.all-local.title", "security.all-local.body", "security.section.permissions",
            "security.permission.accessibility.subtitle", "security.permission.screen-recording.subtitle",
            "security.permission.input-monitoring.subtitle", "security.permission.full-disk-access.subtitle",
            "security.section.bridge", "security.bridge.not-built", "security.badge.yes",
        ].map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.securityLocalOnly
        return [
            ctl(r, "security-local-only", "group", "panel", "security.title"),
            ctl(r, "security-row-telemetry", "status", "status-row", "security.telemetry"),
            ctl(r, "security-row-cloud", "status", "status-row", "security.cloud"),
            ctl(r, "security-row-loopback", "status", "status-row", "security.loopback"),
            ctl(r, "security-row-remote", "status", "status-row", "security.remote"),
            ctl(r, "security-row-recording", "status", "status-row", "security.recording"),
            ctl(r, "permission-accessibility", "status", "status-row", "security.permission-accessibility",
                v: permissions.accessibility.copyKey),
            ctl(r, "permission-screen-recording", "status", "status-row", "security.permission-screen-recording",
                v: permissions.screenRecording.copyKey),
            ctl(r, "permission-input-monitoring", "status", "status-row", "security.permission-input-monitoring",
                v: permissions.inputMonitoring.copyKey),
            ctl(r, "permission-full-disk-access", "status", "status-row", "security.permission-full-disk-access",
                v: permissions.fullDiskAccess.copyKey),
            ctl(r, "bridge-loopback", "status", "status-row", "security.bridge-loopback"),
            ctl(r, "bridge-token", "status", "status-row", "security.bridge-token"),
            ctl(r, "bridge-cloud", "status", "status-row", "security.bridge-cloud"),
        ]
    }
}

struct SecurityView: View {
    let model: SecurityModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { _ in }
            .frame(width: Route.securityLocalOnly.width, height: Route.securityLocalOnly.height, alignment: .topLeading)
            .task { await model.panelDidOpen() }
    }
}
