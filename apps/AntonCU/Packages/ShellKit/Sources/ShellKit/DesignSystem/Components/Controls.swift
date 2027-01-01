//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum ButtonVariant {
    case `default`, primary, danger, ghost
}

struct DesignButtonStyle: ButtonStyle {
    let variant: ButtonVariant
    let small: Bool
    let block: Bool
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(small ? .antonSmallButton : .antonButton)
            .foregroundStyle(foreground)
            .padding(small ? Inset.smallButton : Inset.button)
            .frame(maxWidth: block ? .infinity : nil)
            .background(background)
            .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
            .opacity(isEnabled ? (configuration.isPressed ? Size.pressedOpacity : 1) : Size.disabledOpacity)
            .scaleEffect(configuration.isPressed ? Size.pressScale : 1)
    }

    private var foreground: Color {
        switch variant {
        case .default: .antText
        case .primary: .onAccent
        case .danger: .danger
        case .ghost: .antSecondaryText
        }
    }

    private var background: Color {
        switch variant {
        case .default: .fill1
        case .primary: .accent
        case .danger: .dangerSoft
        case .ghost: .clear
        }
    }
}

struct SpecButton: View {
    let spec: ControlSpec
    var variant: ButtonVariant = .default
    var small: Bool = false
    var block: Bool = false
    var icon: IconName?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: Size.buttonGap) {
                if let icon {
                    IconView(name: icon, size: small ? Size.buttonIcon : Size.inlineIcon)
                }
                VariantCopyText(key: spec.copyKey, variant: spec.valueVariant)
            }
        }
        .buttonStyle(DesignButtonStyle(variant: variant, small: small, block: block))
        .disabled(!spec.isEnabled)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(verbatim: resolvedLabel(spec.a11yLabelKey ?? spec.copyKey, spec)))
    }
}

struct SpecLink: View {
    let spec: ControlSpec
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            CopyText(key: spec.copyKey)
        }
        .buttonStyle(.plain)
        .font(.antonTiny.weight(.semibold))
        .foregroundStyle(Color.accent)
        .disabled(!spec.isEnabled)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(verbatim: resolvedLabel(spec.a11yLabelKey ?? spec.copyKey, spec)))
    }
}

struct SpecIconButton: View {
    let spec: ControlSpec
    let icon: IconName
    var iconSize: CGFloat = Size.inlineIcon
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            IconView(name: icon, size: iconSize)
                .frame(width: Size.iconButton, height: Size.iconButton)
                .background(hovering ? Color.fill1 : Color.clear)
                .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(!spec.isEnabled)
        .onHover { hovering = $0 }
        .foregroundStyle(Color.antSecondaryText)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(verbatim: resolvedLabel(spec.copyKey, spec)))
    }
}

struct SpecSwitch: View {
    let spec: ControlSpec
    let isOn: Bool
    let onToggle: () -> Void

    var body: some View {
        Toggle(isOn: Binding(get: { isOn }, set: { _ in onToggle() })) {
            EmptyView()
        }
        .labelsHidden()
        .toggleStyle(.switch)
        .controlSize(.small)
        .tint(Color.accent)
        .disabled(!spec.isEnabled)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(verbatim: resolvedLabel(spec.copyKey, spec)))
        .accessibilityValue(Text(LocalizedStringKey(isOn ? "state.switch.on" : "state.switch.off")))
    }
}

enum BadgeTone {
    case neutral, ok, warn, danger, primary
}

struct BadgeView<Content: View>: View {
    let tone: BadgeTone
    var icon: IconName?
    let content: Content

    init(tone: BadgeTone = .neutral, icon: IconName? = nil, @ViewBuilder content: () -> Content) {
        self.tone = tone
        self.icon = icon
        self.content = content()
    }

    var body: some View {
        HStack(spacing: Size.badgeGap) {
            if let icon {
                IconView(name: icon, size: Size.badgeIcon)
            }
            content
        }
        .font(.antonBadge)
        .tracking(Size.badgeTracking)
        .foregroundStyle(foreground)
        .padding(Inset.badge)
        .background(background, in: Capsule())
    }

    private var foreground: Color {
        switch tone {
        case .neutral: .antSecondaryText
        case .ok: .positiveOnSoft
        case .warn: .warningOnSoft
        case .danger: .danger
        case .primary: .accent
        }
    }

    private var background: Color {
        switch tone {
        case .neutral: .fill1
        case .ok: .positiveSoft
        case .warn: .warningSoft
        case .danger: .dangerSoft
        case .primary: .accentSoft
        }
    }
}

struct SegmentItem: View {
    let spec: ControlSpec
    let isSelected: Bool

    var body: some View {
        CopyText(key: spec.copyKey)
            .font(.antonSmallButton)
            .foregroundStyle(isSelected ? Color.antText : Color.antSecondaryText)
            .padding(Inset.segmentedItem)
            .background(isSelected ? Color.surface : Color.clear)
            .clipShape(RoundedRectangle(cornerRadius: Radius.xs, style: .continuous))
            .accessibilityElement(children: .ignore)
            .accessibilityIdentifier(spec.a11y)
            .accessibilityLabel(Text(verbatim: resolvedLabel(spec.copyKey, spec)))
    }
}

struct SegmentGroup<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        HStack(spacing: Size.segmentedGap) {
            content()
        }
        .padding(Size.segmentedPadding)
        .background(Color.fill1)
        .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
        .accessibilityElement(children: .contain)
    }
}

private func resolvedLabel(_ key: String, _ spec: ControlSpec) -> String {
    LocalizedCopy.variantValue(for: key, variant: spec.valueVariant)
}
