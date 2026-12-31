//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

struct OnboardingCard: View {
    let model: OnboardingModel
    var showsInlineGuide = true
    let onAction: (String) async -> Void

    var body: some View {
        HStack(alignment: .top, spacing: Space.xl) {
            card
            if showsInlineGuide {
                guide
            }
        }
        .task { await model.panelDidOpen() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var card: some View {
        let cardSpec = controls.spec("onboarding-card")
        let close = controls.spec("close-onboarding")
        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: Space.sm) {
                VStack(alignment: .leading, spacing: 0) {
                    CopyText(key: cardSpec.copyKey)
                        .font(.antonOnboardingTitle)
                        .foregroundStyle(Color.antText)
                    CopyText(key: "onboarding.subtitle")
                        .font(.antonDialogBody)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, Space.xs)
                }
                Spacer(minLength: 0)
                SpecIconButton(spec: close, icon: .x, iconSize: Size.dialogClose) {
                    Task { await onAction(close.testID) }
                }
            }
            CardView {
                VStack(spacing: 0) {
                    permissionRow(
                        icon: .key,
                        testID: "onboarding-permission-accessibility",
                        subtitleKey: "onboarding.accessibility.subtitle",
                        value: model.permissions.accessibility,
                        fallbackKey: "state.permission.missing"
                    )
                    RowDivider()
                    permissionRow(
                        icon: .eye,
                        testID: "onboarding-permission-screen-recording",
                        subtitleKey: "onboarding.screen-recording.subtitle",
                        value: model.permissions.screenRecording,
                        fallbackKey: "state.permission.needs-action"
                    )
                    RowDivider()
                    permissionRow(
                        icon: .lock,
                        testID: "onboarding-permission-full-disk-access",
                        subtitleKey: "onboarding.full-disk-access.subtitle",
                        value: model.permissions.fullDiskAccess,
                        fallbackKey: "state.permission.optional"
                    )
                }
            }
            .padding(.top, Size.headerGap)
            VariantCopyText(key: "onboarding.note.permissions", variant: model.variantIndex)
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, Space.sm)
            stepButtons
            resultLine
        }
        .padding(Inset.onboarding)
        .frame(width: Size.onboardingCardWidth, alignment: .leading)
        .antonPanelBackground(radius: Radius.xl)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(cardSpec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(cardSpec.copyKey)))
    }

    private func permissionRow(
        icon: IconName,
        testID: String,
        subtitleKey: String,
        value: PermissionValue,
        fallbackKey: String
    ) -> some View {
        let spec = controls.spec(testID)
        let valueKey = value.copyKey ?? fallbackKey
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

    private var stepButtons: some View {
        let turnedOn = controls.spec("permissions-turned-on")
        let finish = controls.spec("permissions-finish")
        return HStack(alignment: .bottom, spacing: Size.onboardingStepGap) {
            VStack(alignment: .leading, spacing: Space.xs) {
                CopyText(key: "onboarding.step-1")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                SpecButton(spec: turnedOn, block: true) {
                    Task { await onAction(turnedOn.testID) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .leading, spacing: Space.xs) {
                CopyText(key: "onboarding.step-2")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                SpecButton(spec: finish, variant: .primary, block: true) {
                    Task { await onAction(finish.testID) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.top, Size.onboardingStepTop)
    }

    @ViewBuilder
    private var resultLine: some View {
        if model.step != .idle {
            HStack(alignment: .top, spacing: Size.securityLineGap) {
                IconView(name: .checkCircle, size: Size.securityIcon)
                CopyText(key: model.step == .checked ? "onboarding.result.checked" : "onboarding.result.applied")
                    .font(.antonTiny)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .foregroundStyle(Color.positive)
            .padding(.top, Size.onboardingResultTop)
        }
    }

    private var guide: some View {
        let guideSpec = controls.spec("onboarding-guide")
        let toggle = controls.spec("settings-accessibility-toggle")
        let variant = model.variantIndex
        let accessGranted = model.permissions.accessibility == .granted
        return VStack(alignment: .leading, spacing: 0) {
            SettingsPaneView(
                titleKey: guideSpec.copyKey,
                variant: variant
            ) {
                HStack(alignment: .center, spacing: Size.settingsPaneRowGap) {
                    Text(verbatim: "A")
                        .font(.caption.weight(.heavy))
                        .foregroundStyle(Color.onAccent)
                        .frame(width: Size.statusIcon, height: Size.statusIcon)
                        .background(Color.accent)
                        .clipShape(RoundedRectangle(cornerRadius: Size.reconnectStatusRadius, style: .continuous))
                        .accessibilityHidden(true)
                    CopyText(key: "panel.dashboard")
                        .font(.antonRowTitle)
                        .foregroundStyle(Color.antText)
                    Spacer(minLength: 0)
                    SpecButton(spec: toggle, small: true) {
                        Task { await onAction(toggle.testID) }
                    }
                }
                .padding(Inset.settingsPaneRow)
                .overlay(alignment: .bottom) {
                    Rectangle().fill(Color.antSeparator).frame(height: Size.hairline)
                }
                HStack(alignment: .top, spacing: Size.settingsPaneRowGap) {
                    IconView(name: .arrowRight, size: Size.inlineIcon)
                        .foregroundStyle(Color.accent)
                    VariantCopyText(key: "onboarding.guide.hint", variant: variant)
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(Inset.settingsPaneRow)
            }
            HStack(alignment: .top, spacing: Size.settingsPaneRowGap) {
                if variant == 0 {
                    AppIconDragView(size: Size.statusIcon)
                        .frame(width: Size.statusIcon, height: Size.statusIcon)
                } else {
                    Image(nsImage: AppDragSourceView.iconImage(size: Size.statusIcon))
                        .resizable()
                        .frame(width: Size.statusIcon, height: Size.statusIcon)
                    BadgeView(tone: .primary) {
                        CopyText(key: "onboarding.guide.choose-app")
                    }
                }
                VariantCopyText(key: "onboarding.guide.drag", variant: variant)
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(Inset.securityLine)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.fill1)
            .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
            .padding(.top, Size.onboardingResultTop)
            HStack(spacing: Size.securityLineGap) {
                IconView(name: .checkCircle, size: Size.securityIcon)
                CopyText(key: accessGranted ? "onboarding.guide.status.on" : "onboarding.guide.status.waiting")
                    .font(.antonTiny)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .foregroundStyle(Color.positive)
            .padding(.top, Size.onboardingResultTop)
        }
        .padding(Inset.onboarding)
        .frame(width: Size.onboardingCardWidth, alignment: .leading)
        .antonPanelBackground(radius: Radius.xl)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(guideSpec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(guideSpec.copyKey)))
    }
}
