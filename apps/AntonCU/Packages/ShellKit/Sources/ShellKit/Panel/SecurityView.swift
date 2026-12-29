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
    let presenter: PanelPresenter

    var body: some View {
        PanelScaffold(
            route: .securityLocalOnly,
            rootSpec: controls.spec("security-local-only"),
            titleKey: controls.spec("security-local-only").copyKey,
            subtitleKey: "security.subtitle",
            showBack: true,
            onBack: { presenter.pop() },
            showFooter: false,
            footer: { EmptyView() },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    proposalNote
                    postureSection
                    permissionsSection
                    bridgeSection
                }
            }
        )
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var proposalNote: some View {
        HStack(spacing: Space.sm) {
            ProposalTagView()
            CopyText(key: "security.proposal.note")
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
        }
        .padding(.horizontal, Space.sm)
        .padding(.bottom, Space.xs)
    }

    private var postureSection: some View {
        SectionView("security.section.posture") {
            CardView {
                VStack(alignment: .leading, spacing: 0) {
                    HStack(alignment: .top, spacing: Size.rowGap) {
                        IconTile(
                            icon: .shieldCheck,
                            size: Space.xxxl,
                            glyphSize: Space.xl,
                            neutral: false,
                            accentBackground: true
                        )
                        VStack(alignment: .leading, spacing: Size.rowSubGap) {
                            CopyText(key: "security.all-local.title")
                                .font(.title3.weight(.semibold))
                                .foregroundStyle(Color.antText)
                            CopyText(key: "security.all-local.body")
                                .font(.antonRowSub)
                                .foregroundStyle(Color.antSecondaryText)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    .padding(Inset.cardBody)
                    HorizontalRule()
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(alignment: .top, spacing: Space.xs) {
                            postureRow(icon: .eye, testID: "security-row-telemetry")
                            postureRow(icon: .globe, testID: "security-row-cloud")
                        }
                        HStack(alignment: .top, spacing: Space.xs) {
                            postureRow(icon: .plug, testID: "security-row-loopback")
                            postureRow(icon: .lock, testID: "security-row-remote")
                        }
                        postureRow(icon: .record, testID: "security-row-recording")
                    }
                    .padding(Space.xs)
                }
            }
        }
    }

    private func postureRow(icon: IconName, testID: String) -> some View {
        let spec = controls.spec(testID)
        return StatusRowView(
            icon: icon,
            titleKey: spec.copyKey,
            identifier: spec.a11y,
            a11yLabelKey: spec.copyKey,
            a11yValue: LocalizedCopy.variantValue(for: "security.badge.yes", variant: 0)
        ) {
            yesBadge
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var yesBadge: some View {
        BadgeView(tone: .ok, icon: .check) {
            CopyText(key: "security.badge.yes")
        }
    }

    private var permissionsSection: some View {
        SectionView("security.section.permissions") {
            CardView {
                VStack(spacing: 0) {
                    permissionRow(
                        icon: .checkCircle,
                        testID: "permission-accessibility",
                        subtitleKey: "security.permission.accessibility.subtitle",
                        value: model.permissions.accessibility
                    )
                    RowDivider()
                    permissionRow(
                        icon: .eye,
                        testID: "permission-screen-recording",
                        subtitleKey: "security.permission.screen-recording.subtitle",
                        value: model.permissions.screenRecording
                    )
                    RowDivider()
                    permissionRow(
                        icon: .computer,
                        testID: "permission-input-monitoring",
                        subtitleKey: "security.permission.input-monitoring.subtitle",
                        value: model.permissions.inputMonitoring
                    )
                    RowDivider()
                    permissionRow(
                        icon: .lock,
                        testID: "permission-full-disk-access",
                        subtitleKey: "security.permission.full-disk-access.subtitle",
                        value: model.permissions.fullDiskAccess
                    )
                }
            }
        }
    }

    private func permissionRow(
        icon: IconName,
        testID: String,
        subtitleKey: String,
        value: PermissionValue
    ) -> some View {
        let spec = controls.spec(testID)
        let valueKey = value.copyKey ?? "state.permission.missing"
        let tone: BadgeTone = switch value {
        case .granted: .ok
        case .missing, .needsAction: .warn
        default: .neutral
        }
        return StatusRowView(
            icon: icon,
            titleKey: spec.copyKey,
            subtitleKey: subtitleKey,
            identifier: spec.a11y,
            a11yLabelKey: spec.copyKey,
            a11yValue: LocalizedCopy.variantValue(for: valueKey, variant: 0)
        ) {
            BadgeView(tone: tone) {
                CopyText(key: valueKey)
            }
        }
    }

    private var bridgeSection: some View {
        SectionView("security.section.bridge") {
            CardView {
                VStack(alignment: .leading, spacing: 0) {
                    bridgeRow(icon: .plug, testID: "bridge-loopback")
                    RowDivider()
                    bridgeRow(icon: .key, testID: "bridge-token")
                    RowDivider()
                    bridgeRow(icon: .globe, testID: "bridge-cloud")
                    CopyText(key: "security.bridge.not-built")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .padding(.horizontal, Space.sm)
                        .padding(.vertical, Space.sm)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }

    private func bridgeRow(icon: IconName, testID: String) -> some View {
        let spec = controls.spec(testID)
        return StatusRowView(
            icon: icon,
            titleKey: spec.copyKey,
            identifier: spec.a11y,
            a11yLabelKey: spec.copyKey,
            a11yValue: LocalizedCopy.variantValue(for: "security.badge.yes", variant: 0)
        ) {
            yesBadge
        }
    }
}
