//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

// swiftlint:disable:next type_body_length
struct DashboardView: View {
    let model: DashboardModel
    let presenter: PanelPresenter

    var body: some View {
        ZStack {
            panel
            if model.safariSetupOpen {
                safariSetupDialog
            }
            if model.restartPending {
                restartDialog
            }
        }
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    var texts: [TextSpec] {
        let noticeKeys = [model.launchAgentNoticeKey].compactMap { $0 }
        return (noticeKeys + model.errorKeys).map { TextSpec($0) }
    }

    private var panel: some View {
        PanelScaffold(
            route: .dashboard,
            rootSpec: controls.spec("panel-dashboard"),
            titleKey: controls.spec("panel-dashboard").copyKey,
            subtitleKey: "panel.subtitle",
            settingsSpec: controls.spec("open-settings"),
            onSettings: { presenter.push(.settingsUpdates) },
            footer: {
                PanelFooterBar(
                    version: model.footerVersion,
                    updateKey: model.updateStateKey,
                    checkSpec: controls.spec("check-updates"),
                    quitSpec: controls.spec("quit"),
                    onAction: { await model.handle($0) }
                )
            },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    notice
                    SecurityLineView(
                        textKey: controls.spec("security-line").copyKey,
                        identifier: controls.spec("security-line").a11y
                    )
                    computerAppsRow
                    browserBridgeRow
                    safariMCPRow
                    safariMCPStatus
                    safariAutomationLine
                    safariNote
                    automaticConnectionSection
                    if model.showsPermissionsSection {
                        permissionsSection
                    }
                }
            }
        )
    }

    @ViewBuilder
    private var notice: some View {
        let keys = model.launchAgentNoticeKey.map { [$0] } ?? []
        let allKeys = keys + model.errorKeys
        if !allKeys.isEmpty {
            VStack(alignment: .leading, spacing: Space.xs) {
                ForEach(allKeys, id: \.self) { key in
                    CopyText(key: key)
                        .font(.antonTiny)
                        .foregroundStyle(Color.danger)
                }
            }
            .padding(Inset.cardBody)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.dangerSoft)
            .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
            .padding(.bottom, Space.sm)
        }
    }

    private var computerAppsRow: some View {
        let toggle = controls.spec("toggle-computer-apps")
        let open = controls.spec("open-computer-apps")
        return RowView(
            icon: .computer,
            titleKey: toggle.copyKey,
            subtitleKey: "panel.row.computer-apps.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                BadgeView(tone: (model.desktopAccess == .on) ? .ok : .neutral) {
                    CopyText(key: (model.desktopAccess == .on) ? "state.switch.on" : "state.switch.off")
                }
                SpecSwitch(spec: toggle, isOn: model.desktopAccess == .on) {
                    Task { await model.handle(toggle.testID) }
                }
                SpecIconButton(spec: open, icon: .chevronRight, iconSize: Size.statusIconGlyph) {
                    presenter.push(.computerApps)
                }
            }
        }
    }

    private var browserBridgeRow: some View {
        let row = controls.spec("toggle-browser-connection")
        let open = controls.spec("open-browser-bridge")
        let valueKey = row.valueKey ?? "state.connection.not-set-up"
        return RowView(
            icon: .browser,
            titleKey: row.copyKey,
            subtitleKey: "panel.row.browser-bridge.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                BadgeView(tone: .neutral) {
                    VariantCopyText(key: valueKey, variant: row.valueVariant)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityIdentifier(row.a11y)
                .accessibilityLabel(Text(LocalizedStringKey(row.copyKey)))
                .accessibilityValue(Text(LocalizedStringKey(valueKey)))
                SpecIconButton(spec: open, icon: .chevronRight, iconSize: Size.statusIconGlyph) {
                    presenter.push(.browserBridge)
                }
            }
        }
    }

    private var safariMCPRow: some View {
        let row = controls.spec("toggle-safari-mcp")
        return RowView(
            icon: .globe,
            titleKey: row.copyKey,
            subtitleKey: "panel.row.safari-mcp.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                BadgeView(tone: model.safariMCPEnabled ? .ok : .neutral) {
                    CopyText(key: model.safariMCPEnabled ? "state.switch.on" : "state.switch.off")
                }
                SpecSwitch(spec: row, isOn: model.safariMCPEnabled) {
                    Task { await model.handle(row.testID) }
                }
            }
        }
    }

    private var safariMCPStatus: some View {
        let spec = controls.spec("safari-mcp-status")
        return VariantCopyText(key: spec.copyKey, variant: spec.valueVariant)
            .font(.antonTiny)
            .foregroundStyle(Color.antSecondaryText)
            .padding(.horizontal, Space.sm)
            .padding(.bottom, Space.sm)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .ignore)
            .accessibilityIdentifier(spec.a11y)
            .accessibilityLabel(Text(LocalizedStringKey(spec.a11yLabelKey ?? spec.copyKey)))
            .accessibilityValue(
                Text(verbatim: LocalizedCopy.variantValue(for: spec.copyKey, variant: spec.valueVariant))
            )
    }

    private var safariAutomationLine: some View {
        let spec = controls.spec("safari-automation-status")
        let check = controls.spec("check-safari-automation")
        let setup = controls.spec("open-safari-setup")
        let valueKey = spec.valueKey ?? "state.safari-automation.not-verified"
        let tone: BadgeTone = switch model.safariAutomationKey {
        case "state.safari-automation.enabled": .ok
        case "state.safari-automation.disabled": .warn
        case "state.safari-automation.checking": .primary
        default: .neutral
        }
        let label = LocalizedCopy.variantValue(for: valueKey, variant: spec.valueVariant)
        return HStack(spacing: Size.rowTrailingGap) {
            CopyText(key: spec.copyKey)
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
            BadgeView(tone: tone) {
                VariantCopyText(key: valueKey, variant: spec.valueVariant)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityIdentifier(spec.a11y)
            .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
            .accessibilityValue(Text(verbatim: label))
            SpecButton(spec: check, small: true, icon: .refresh) {
                Task { await model.handle(check.testID) }
            }
            SpecButton(spec: setup, small: true) {
                Task { await model.handle(setup.testID) }
            }
        }
        .padding(.horizontal, Space.sm)
        .padding(.bottom, Space.sm)
    }

    private var safariNote: some View {
        CopyText(key: "panel.safari-mcp.note")
            .font(.antonTiny)
            .foregroundStyle(Color.antSecondaryText)
            .padding(.horizontal, Space.sm)
            .padding(.bottom, Space.sm)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var automaticConnectionSection: some View {
        SectionView("panel.section.automatic-connection") {
            CardView {
                VStack(spacing: 0) {
                    agentRow(id: "claude", initials: "CC", tone: .anthropic)
                    agentRow(id: "codex", initials: "CX", tone: .openai)
                    agentRow(id: "gemini", initials: "GM", tone: .google)
                    agentRow(id: "kimi", initials: "KM", tone: .moonshot)
                }
            }
            HStack(spacing: Size.rowTrailingGap) {
                CopyText(key: "panel.note.send-setup")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                Spacer(minLength: 0)
                SpecLink(spec: controls.spec("open-agent-connections")) {
                    presenter.push(.agentConnections)
                }
            }
            .padding(.horizontal, Space.sm)
            .padding(.top, Space.sm)
        }
    }

    private func agentRow(id: String, initials: String, tone: AgentTone) -> some View {
        let row = controls.spec("agent-\(id)")
        let toggle = controls.spec("toggle-agent-\(id)")
        let state = model.agentRows.first { $0.testID == row.testID }
        let detailKey = state?.detailKey ?? "state.agent.not-detected"
        return AgentRowView(
            nameKey: row.copyKey,
            initials: initials,
            tone: tone,
            detailKey: detailKey,
            identifier: row.a11y
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                if state?.isEnabled == true {
                    BadgeView(tone: .ok) {
                        CopyText(key: "panel.agent.badge.enabled")
                    }
                }
                SpecButton(spec: toggle, small: true) {
                    Task { await model.handle(toggle.testID) }
                }
            }
        }
    }

    private var permissionsSection: some View {
        SectionView("panel.section.permissions") {
            CardView {
                VStack(alignment: .leading, spacing: Space.sm) {
                    HStack(alignment: .center, spacing: Space.sm) {
                        VStack(alignment: .leading, spacing: Size.rowSubGap) {
                            HStack(spacing: Size.securityLineGap) {
                                IconView(name: .alert, size: Size.inlineIcon)
                                    .foregroundStyle(Color.warning)
                                CopyText(key: "panel.permissions.title")
                                    .font(.antonRowTitle)
                                    .foregroundStyle(Color.antText)
                            }
                            VariantCopyText(key: model.permissionSummaryKey, variant: model.permissionSummaryVariant)
                                .font(.antonRowSub)
                                .foregroundStyle(Color.antSecondaryText)
                        }
                        Spacer(minLength: 0)
                        SpecButton(spec: controls.spec("grant-permissions"), variant: .primary, small: true) {
                            Task { await presenter.beginPermissionGuide(from: .dashboard) }
                        }
                    }
                    HStack(spacing: Size.securityLineGap) {
                        IconView(name: .eye, size: Size.buttonIcon)
                            .foregroundStyle(Color.antSecondaryText)
                        CopyText(key: "panel.permissions.note")
                            .font(.antonTiny)
                            .foregroundStyle(Color.antSecondaryText)
                    }
                }
                .padding(Inset.cardBody)
            }
        }
    }

    private var safariSetupDialog: some View {
        let dialog = controls.spec("safari-setup-dialog")
        let steps = controls.spec("safari-automation-steps")
        let open = controls.spec("open-safari-settings")
        let optional = controls.spec("safari-driver-optional")
        let copySpec = controls.spec("copy-safaridriver-enable")
        let close = controls.spec("close-safari-setup")
        let done = controls.spec("safari-setup-done")
        return DialogOverlay(
            titleKey: dialog.copyKey,
            identifier: dialog.a11y,
            content: {
                safariAutomationSteps(spec: steps)
                HStack {
                    SpecButton(spec: open, small: true, icon: .external) {
                        Task { await model.handle(open.testID) }
                    }
                    Spacer(minLength: 0)
                }
                CopyText(key: optional.copyKey)
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityElement(children: .ignore)
                    .accessibilityIdentifier(optional.a11y)
                    .accessibilityLabel(Text(LocalizedStringKey(optional.copyKey)))
                HStack {
                    SpecButton(spec: copySpec, small: true, icon: .copy) {
                        Task { await model.handle(copySpec.testID) }
                    }
                    Spacer(minLength: 0)
                }
            },
            footer: {
                SpecButton(spec: close, small: true) {
                    Task { await model.handle(close.testID) }
                }
                SpecButton(spec: done, variant: .primary, small: true) {
                    Task { await model.handle(done.testID) }
                }
            }
        )
    }

    private func safariAutomationSteps(spec: ControlSpec) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            ForEach(0 ..< 3, id: \.self) { index in
                HStack(alignment: .top, spacing: Space.xs) {
                    Text(verbatim: "\(index + 1).")
                        .font(.antonDialogBody)
                        .foregroundStyle(Color.antSecondaryText)
                    VariantCopyText(key: spec.copyKey, variant: index)
                        .font(.antonDialogBody)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
    }

    private var restartDialog: some View {
        let dialog = controls.spec("restart-safari-dialog")
        let dismiss = controls.spec("dismiss-restart-safari")
        let check = controls.spec("check-safari-restart")
        let open = controls.spec("open-safari")
        return DialogOverlay(
            titleKey: dialog.copyKey,
            identifier: dialog.a11y,
            content: {
                CopyText(key: "panel.restart-safari-dialog.body")
                    .font(.antonDialogBody)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
                HStack {
                    SpecButton(spec: open, variant: .ghost, small: true, icon: .external) {
                        Task { await model.handle(open.testID) }
                    }
                    Spacer(minLength: 0)
                }
                .padding(.top, Space.xs)
            },
            footer: {
                SpecButton(spec: dismiss, small: true) {
                    Task { await model.handle(dismiss.testID) }
                }
                SpecButton(spec: check, variant: .primary, small: true) {
                    Task { await model.handle(check.testID) }
                }
            }
        )
    }
}
