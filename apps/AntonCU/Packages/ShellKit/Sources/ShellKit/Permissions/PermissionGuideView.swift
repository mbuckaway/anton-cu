//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

struct PermissionGuideView: View {
    let model: PermissionGuideModel
    let onAction: (String) async -> Void

    var body: some View {
        let controls = model.controls
        VStack(alignment: .leading, spacing: 0) {
            header(controls)
            stepIndicator(controls)
            hintRow
            appAffordance(controls)
            statusLine
            applyButton(controls)
        }
        .padding(Inset.onboarding)
        .frame(width: Size.onboardingCardWidth, alignment: .leading)
        .antonPanelBackground(radius: Radius.xl)
        .accessibilityElement(children: .contain)
    }

    private func header(_ controls: [ControlSpec]) -> some View {
        let close = controls.spec("guide-close")
        return HStack(alignment: .top, spacing: Space.sm) {
            HStack(spacing: Space.sm) {
                IconView(name: .gear, size: Size.securityIcon)
                    .foregroundStyle(Color.antSecondaryText)
                VariantCopyText(key: "onboarding.guide", variant: model.variantIndex)
                    .font(.antonRowTitle)
                    .foregroundStyle(Color.antText)
            }
            Spacer(minLength: 0)
            SpecIconButton(spec: close, icon: .x, iconSize: Size.dialogClose) {
                Task { await onAction(close.testID) }
            }
        }
    }

    private func stepIndicator(_ controls: [ControlSpec]) -> some View {
        HStack(spacing: Space.sm) {
            step(controls.spec("guide-step-accessibility"), phase: .accessibility)
            step(controls.spec("guide-step-screen-recording"), phase: .screenRecording)
            step(controls.spec("guide-step-done"), phase: .done)
            Spacer(minLength: 0)
        }
        .padding(.top, Size.onboardingResultTop)
    }

    private func step(_ spec: ControlSpec, phase: PermissionGuidePhase) -> some View {
        let isCurrent = model.phase == phase
        let isComplete = stepOrder(phase) < stepOrder(model.phase)
        let color: Color = isCurrent ? .accent : (isComplete ? .positive : .antSecondaryText)
        return HStack(spacing: Space.xs) {
            if isComplete {
                IconView(name: .check, size: Size.badgeIcon)
            }
            CopyText(key: spec.copyKey)
                .font(.antonTiny.weight(isCurrent ? .semibold : .regular))
        }
        .foregroundStyle(color)
        .accessibilityElement(children: .ignore)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
    }

    private func stepOrder(_ phase: PermissionGuidePhase) -> Int {
        switch phase {
        case .accessibility: 0
        case .screenRecording: 1
        case .done: 2
        }
    }

    private var hintRow: some View {
        VariantCopyText(key: model.hintKey, variant: model.variantIndex)
            .font(.antonTiny)
            .foregroundStyle(Color.antSecondaryText)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, Space.md)
    }

    @ViewBuilder
    private func appAffordance(_ controls: [ControlSpec]) -> some View {
        if model.phase != .done {
            if model.showsDragAffordance {
                dragAffordance(controls.spec("guide-app-drag"))
            } else {
                chooseAppRow(controls.spec("guide-app-choose"))
            }
        }
    }

    private func dragAffordance(_ spec: ControlSpec) -> some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            HStack(spacing: Space.sm) {
                AppIconDragView(size: AppDragSourceView.iconSize)
                    .frame(width: AppDragSourceView.iconSize, height: AppDragSourceView.iconSize)
                    .accessibilityElement(children: .ignore)
                    .accessibilityIdentifier(spec.a11y)
                    .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
                CopyText(key: "panel.dashboard")
                    .font(.antonRowTitle)
                    .foregroundStyle(Color.antText)
                Spacer(minLength: 0)
            }
            .padding(Inset.settingsPaneRow)
            .background(Color.fill1)
            .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
            VariantCopyText(key: "onboarding.guide.drag", variant: model.variantIndex)
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.top, Space.md)
    }

    private func chooseAppRow(_ spec: ControlSpec) -> some View {
        HStack(alignment: .center, spacing: Space.sm) {
            Image(nsImage: AppDragSourceView.iconImage(size: AppDragSourceView.iconSize))
                .resizable()
                .frame(width: AppDragSourceView.iconSize, height: AppDragSourceView.iconSize)
            VStack(alignment: .leading, spacing: Space.xs) {
                HStack(spacing: Space.sm) {
                    CopyText(key: "panel.dashboard")
                        .font(.antonRowTitle)
                        .foregroundStyle(Color.antText)
                    BadgeView(tone: .primary) {
                        CopyText(key: "onboarding.guide.choose-app")
                    }
                }
                VariantCopyText(key: "onboarding.guide.drag", variant: model.variantIndex)
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
        }
        .padding(Inset.settingsPaneRow)
        .background(Color.fill1)
        .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
        .padding(.top, Space.md)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
    }

    private var statusLine: some View {
        let isPositive = model.phase == .done || statusGranted
        return HStack(spacing: Size.securityLineGap) {
            IconView(name: .checkCircle, size: Size.securityIcon)
            VariantCopyText(key: model.statusKey, variant: model.variantIndex)
                .font(.antonTiny)
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(isPositive ? Color.positive : Color.antSecondaryText)
        .padding(.top, Size.onboardingResultTop)
    }

    private var statusGranted: Bool {
        switch model.phase {
        case .accessibility: model.permissions.accessibility == .granted
        case .screenRecording: model.permissions.screenRecording == .granted
        case .done: true
        }
    }

    @ViewBuilder
    private func applyButton(_ controls: [ControlSpec]) -> some View {
        if model.phase == .screenRecording {
            let apply = controls.spec("permissions-apply")
            SpecButton(spec: apply, variant: .primary, block: true) {
                Task { await onAction(apply.testID) }
            }
            .padding(.top, Space.md)
        }
    }
}
