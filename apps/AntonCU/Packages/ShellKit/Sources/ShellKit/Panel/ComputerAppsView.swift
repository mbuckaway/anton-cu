//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct ComputerAppsView: View {
    let model: ComputerAppsModel
    let presenter: PanelPresenter

    var body: some View {
        PanelScaffold(
            route: .computerApps,
            rootSpec: controls.spec("computer-apps"),
            titleKey: controls.spec("computer-apps").copyKey,
            subtitleKey: "computer-apps.subtitle",
            showBack: true,
            onBack: { presenter.pop() },
            footer: {
                PanelFooterBar(
                    version: model.footerVersion,
                    updateKey: model.updateStateKey,
                    checkSpec: controls.spec("check-updates"),
                    onAction: { await model.handle($0) }
                )
            },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    desktopAccessRow
                    warningCard
                    permissionsSection
                    capabilitiesSection
                    SecurityLineView(
                        textKey: controls.spec("security-line").copyKey,
                        identifier: controls.spec("security-line").a11y
                    )
                }
            }
        )
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var desktopAccessRow: some View {
        let toggle = controls.spec("toggle-desktop-access")
        return RowView(
            icon: .computer,
            titleKey: toggle.copyKey,
            subtitleKey: "computer-apps.desktop-access.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                BadgeView(tone: model.desktopAccess == .on ? .ok : .neutral) {
                    CopyText(key: model.desktopAccess == .on ? "state.switch.on" : "state.switch.off")
                }
                SpecSwitch(spec: toggle, isOn: model.desktopAccess == .on) {
                    Task { await model.toggleDesktopAccess() }
                }
            }
        }
    }

    private var warningCard: some View {
        CardView {
            HStack(alignment: .top, spacing: Space.sm) {
                IconView(name: .alert, size: Size.inlineIcon)
                    .foregroundStyle(Color.warning)
                CopyText(key: "computer-apps.warning.desktop-access")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(Inset.cardBody)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.warningSoft)
        }
    }

    private var permissionsSection: some View {
        SectionView("computer-apps.section.permissions") {
            CardView {
                VStack(spacing: 0) {
                    permissionRow(
                        testID: "permission-accessibility",
                        icon: .key,
                        titleKey: controls.spec("permission-accessibility").copyKey,
                        subtitleKey: "computer-apps.permission.accessibility.subtitle",
                        value: model.permissions.accessibility,
                        actionID: "open-accessibility-settings"
                    )
                    RowDivider()
                    permissionRow(
                        testID: "permission-screen-recording",
                        icon: .eye,
                        titleKey: controls.spec("permission-screen-recording").copyKey,
                        subtitleKey: "computer-apps.permission.screen-recording.subtitle",
                        value: model.permissions.screenRecording,
                        actionID: "open-screen-recording-settings"
                    )
                    RowDivider()
                    permissionRow(
                        testID: "permission-input-monitoring",
                        icon: .clock,
                        titleKey: controls.spec("permission-input-monitoring").copyKey,
                        subtitleKey: "computer-apps.permission.input-monitoring.subtitle",
                        value: model.permissions.inputMonitoring,
                        actionID: nil
                    )
                    RowDivider()
                    permissionRow(
                        testID: "permission-full-disk-access",
                        icon: .lock,
                        titleKey: controls.spec("permission-full-disk-access").copyKey,
                        subtitleKey: "computer-apps.permission.full-disk-access.subtitle",
                        value: model.permissions.fullDiskAccess,
                        actionID: "open-full-disk-access-settings"
                    )
                }
            }
            CopyText(key: "computer-apps.note.full-disk-access")
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .padding(.horizontal, Space.sm)
                .padding(.top, Space.xs)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    // swiftlint:disable:next function_parameter_count
    private func permissionRow(
        testID: String,
        icon: IconName,
        titleKey: String,
        subtitleKey: String,
        value: PermissionValue,
        actionID: String?
    ) -> some View {
        let spec = controls.spec(testID)
        let valueKey = value.copyKey ?? "state.permission.missing"
        let tone = Self.tone(for: value)
        return StatusRowView(
            icon: icon,
            titleKey: titleKey,
            subtitleKey: subtitleKey,
            identifier: spec.a11y,
            a11yLabelKey: titleKey,
            a11yValue: LocalizedCopy.variantValue(for: valueKey, variant: 0),
            status: {
                BadgeView(tone: tone) {
                    CopyText(key: valueKey)
                }
            },
            action: {
                if let actionID {
                    let actionSpec = controls.spec(actionID)
                    SpecButton(spec: actionSpec, small: true) {
                        Task { await open(actionID) }
                    }
                }
            }
        )
    }

    private var capabilitiesSection: some View {
        SectionView("computer-apps.section.capabilities") {
            CardView {
                VStack(spacing: 0) {
                    capabilityRow(
                        icon: .list,
                        titleKey: "computer-apps.capability.observation",
                        subtitleKey: "computer-apps.capability.observation.subtitle",
                        badgeKey: "state.capability.included",
                        tone: .ok,
                        iconBadge: .check
                    )
                    RowDivider()
                    capabilityRow(
                        icon: .key,
                        titleKey: "computer-apps.capability.input",
                        subtitleKey: "computer-apps.capability.input.subtitle",
                        badgeKey: "state.capability.included",
                        tone: .ok,
                        iconBadge: .check
                    )
                    RowDivider()
                    capabilityRow(
                        icon: .eye,
                        titleKey: "computer-apps.capability.screenshots",
                        subtitleKey: "computer-apps.capability.screenshots.subtitle",
                        badgeKey: "state.capability.included",
                        tone: .ok,
                        iconBadge: .check
                    )
                    RowDivider()
                    capabilityRow(
                        icon: .record,
                        titleKey: "computer-apps.capability.recording",
                        subtitleKey: "computer-apps.capability.recording.subtitle",
                        badgeKey: "state.capability.opt-in",
                        tone: .primary,
                        iconBadge: nil
                    )
                }
            }
        }
    }

    // swiftlint:disable:next function_parameter_count
    private func capabilityRow(
        icon: IconName,
        titleKey: String,
        subtitleKey: String,
        badgeKey: String,
        tone: BadgeTone,
        iconBadge: IconName?
    ) -> some View {
        StatusRowView(icon: icon, titleKey: titleKey, subtitleKey: subtitleKey) {
            BadgeView(tone: tone, icon: iconBadge) {
                CopyText(key: badgeKey)
            }
        }
    }

    private func open(_ testID: String) async {
        await presenter.handleComputerAppsAction(testID)
    }

    private static func tone(for value: PermissionValue) -> BadgeTone {
        switch value {
        case .granted: .ok
        case .missing, .needsAction: .warn
        case .notRequired, .optional, .unknown: .neutral
        }
    }
}
