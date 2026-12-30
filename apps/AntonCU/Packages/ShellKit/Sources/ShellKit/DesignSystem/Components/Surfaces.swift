//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

// swiftlint:disable file_length

struct LogoMark: View {
    var body: some View {
        Text(verbatim: "A")
            .font(.title2.weight(.heavy))
            .foregroundStyle(Color.onAccent)
            .frame(width: Size.panelLogo, height: Size.panelLogo)
            .background(
                LinearGradient(
                    colors: [Color.accent, Color.logoGradientEnd],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                ),
                in: RoundedRectangle(cornerRadius: Size.logoRadius, style: .continuous)
            )
            .accessibilityHidden(true)
    }
}

struct PanelScaffold<Content: View, Footer: View>: View {
    let route: Route
    let rootSpec: ControlSpec
    let titleKey: String
    var subtitleKey: String?
    var subtitleText: String?
    var showBack: Bool = false
    var onBack: () -> Void = {}
    var settingsSpec: ControlSpec?
    var onSettings: (() -> Void)?
    var showFooter: Bool = true
    let footer: Footer
    let content: Content

    init(
        route: Route,
        rootSpec: ControlSpec,
        titleKey: String,
        subtitleKey: String? = nil,
        subtitleText: String? = nil,
        showBack: Bool = false,
        onBack: @escaping () -> Void = {},
        settingsSpec: ControlSpec? = nil,
        onSettings: (() -> Void)? = nil,
        showFooter: Bool = true,
        @ViewBuilder footer: () -> Footer,
        @ViewBuilder content: () -> Content
    ) {
        self.route = route
        self.rootSpec = rootSpec
        self.titleKey = titleKey
        self.subtitleKey = subtitleKey
        self.subtitleText = subtitleText
        self.showBack = showBack
        self.onBack = onBack
        self.settingsSpec = settingsSpec
        self.onSettings = onSettings
        self.showFooter = showFooter
        self.footer = footer()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            bodyContent
            if showFooter {
                footer
                    .frame(height: Size.footerHeight)
                    .overlay(alignment: .top) {
                        Rectangle().fill(Color.antSeparator).frame(height: Size.hairline)
                    }
            }
        }
        .frame(width: route.width, height: route.height, alignment: .topLeading)
        .antonPanelBackground(radius: Radius.lg)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(rootSpec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(rootSpec.copyKey)))
    }

    private var header: some View {
        HStack(alignment: .top, spacing: Size.headerGap) {
            LogoMark()
            VStack(alignment: .leading, spacing: 0) {
                if showBack {
                    Button(action: onBack) {
                        HStack(spacing: Space.xs) {
                            IconView(name: .chevronLeft, size: Size.securityIcon)
                            CopyText(key: "panel.dashboard")
                        }
                    }
                    .buttonStyle(.plain)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(Color.antSecondaryText)
                    .accessibilityIdentifier("chrome.panel-back")
                    .accessibilityLabel(Text(LocalizedStringKey("panel.dashboard")))
                }
                CopyText(key: titleKey)
                    .font(.antonPanelTitle)
                    .foregroundStyle(Color.antText)
                    .padding(.top, showBack ? 0 : Size.headerTop)
                if let subtitleText {
                    Text(verbatim: subtitleText)
                        .font(.antonPanelSubtitle)
                        .foregroundStyle(Color.antSecondaryText)
                } else if let subtitleKey {
                    CopyText(key: subtitleKey)
                        .font(.antonPanelSubtitle)
                        .foregroundStyle(Color.antSecondaryText)
                }
            }
            Spacer(minLength: 0)
            if let settingsSpec, let onSettings {
                SpecIconButton(spec: settingsSpec, icon: .gear, iconSize: 17, action: onSettings)
            }
        }
        .padding(Inset.panelHeader)
        .frame(height: showBack ? Size.headerWithBackHeight : Size.headerHeight, alignment: .topLeading)
    }

    @ViewBuilder
    private var bodyContent: some View {
        let contentView = content
            .padding(Inset.panelBody)
            .frame(maxWidth: .infinity, alignment: .leading)
        if route.overflows {
            ScrollView(.vertical, showsIndicators: true) {
                contentView
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            contentView
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .clipped()
        }
    }
}

struct PanelFooterBar: View {
    let version: String
    let updateKey: String
    let checkSpec: ControlSpec
    var quitSpec: ControlSpec?
    let onAction: (String) async -> Void

    var body: some View {
        HStack(spacing: Size.footerGap) {
            Text(verbatim: version)
                .font(.antonFooterVersion)
                .foregroundStyle(Color.antTertiaryText)
            Text(verbatim: "·")
                .foregroundStyle(Color.antTertiaryText)
            VariantCopyText(key: updateKey)
                .font(.antonTiny)
                .foregroundStyle(Color.antTertiaryText)
            Spacer(minLength: 0)
            SpecButton(spec: checkSpec, small: true, icon: .refresh) {
                Task { await onAction(checkSpec.testID) }
            }
            if let quitSpec {
                SpecButton(spec: quitSpec, small: true) {
                    Task { await onAction(quitSpec.testID) }
                }
            }
        }
        .padding(Inset.panelFooter)
        .background(Color.surface.opacity(Size.footerFillOpacity))
    }
}

struct SectionView<Content: View>: View {
    let titleKey: String
    @ViewBuilder let content: () -> Content

    init(_ titleKey: String, @ViewBuilder content: @escaping () -> Content) {
        self.titleKey = titleKey
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            CopyText(key: titleKey)
                .font(.antonSectionTitle)
                .textCase(.uppercase)
                .tracking(Size.sectionTracking)
                .foregroundStyle(Color.antSecondaryText)
                .padding(Inset.sectionTitle)
            content()
        }
        .padding(.top, Size.sectionTop)
    }
}

struct CardView<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        content()
            .background(Color.surface.opacity(Size.cardFillOpacity))
            .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: Radius.md, style: .continuous)
                    .strokeBorder(Color.antSeparator, lineWidth: Size.cardBorder)
            }
    }
}

struct RowDivider: View {
    var body: some View {
        Rectangle()
            .fill(Color.antSeparator)
            .frame(height: Size.hairline)
            .padding(.horizontal, Space.sm)
    }
}

struct IconTile: View {
    let icon: IconName
    var size: CGFloat = Size.rowIcon
    var glyphSize: CGFloat = Size.rowIconGlyph
    var neutral: Bool = false
    var accentBackground: Bool = true

    var body: some View {
        IconView(name: icon, size: glyphSize)
            .foregroundStyle(
                neutral ? Color.antSecondaryText : (accentBackground ? Color.accent : Color.antSecondaryText)
            )
            .frame(width: size, height: size)
            .background(neutral ? Color.fill1 : (accentBackground ? Color.accentSoft : Color.fill1))
            .clipShape(RoundedRectangle(cornerRadius: Size.rowIconRadius, style: .continuous))
    }
}

struct RowView<Trailing: View>: View {
    let icon: IconName
    let titleKey: String
    var subtitleKey: String?
    var neutralIcon: Bool = false
    let trailing: Trailing

    init(
        icon: IconName,
        titleKey: String,
        subtitleKey: String? = nil,
        neutralIcon: Bool = false,
        @ViewBuilder trailing: () -> Trailing
    ) {
        self.icon = icon
        self.titleKey = titleKey
        self.subtitleKey = subtitleKey
        self.neutralIcon = neutralIcon
        self.trailing = trailing()
    }

    var body: some View {
        HStack(alignment: .center, spacing: Size.rowGap) {
            IconTile(icon: icon, neutral: neutralIcon)
            VStack(alignment: .leading, spacing: 0) {
                CopyText(key: titleKey)
                    .font(.antonRowTitle)
                    .foregroundStyle(Color.antText)
                if let subtitleKey {
                    CopyText(key: subtitleKey)
                        .font(.antonRowSub)
                        .foregroundStyle(Color.antSecondaryText)
                        .padding(.top, Size.rowSubGap)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(Inset.row)
    }
}

struct StatusRowView<Status: View, Action: View>: View {
    let icon: IconName
    let titleKey: String
    var subtitleKey: String?
    var identifier: String?
    var a11yLabelKey: String?
    var a11yValue: String?
    let status: Status
    let action: Action

    init(
        icon: IconName,
        titleKey: String,
        subtitleKey: String? = nil,
        identifier: String? = nil,
        a11yLabelKey: String? = nil,
        a11yValue: String? = nil,
        @ViewBuilder status: () -> Status,
        @ViewBuilder action: () -> Action
    ) {
        self.icon = icon
        self.titleKey = titleKey
        self.subtitleKey = subtitleKey
        self.identifier = identifier
        self.a11yLabelKey = a11yLabelKey
        self.a11yValue = a11yValue
        self.status = status()
        self.action = action()
    }

    var body: some View {
        HStack(alignment: .center, spacing: Size.statusRowGap) {
            IconTile(
                icon: icon,
                size: Size.statusIcon,
                glyphSize: Size.statusIconGlyph,
                neutral: true,
                accentBackground: false
            )
            VStack(alignment: .leading, spacing: 0) {
                CopyText(key: titleKey)
                    .font(.antonStatusRowTitle)
                    .foregroundStyle(Color.antText)
                if let subtitleKey {
                    CopyText(key: subtitleKey)
                        .font(.antonRowSub)
                        .foregroundStyle(Color.antSecondaryText)
                        .padding(.top, Size.statusSubTop)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            status
            action
        }
        .padding(Inset.statusRow)
        .accessibilityElement(children: .contain)
        .modifier(OptionalIdentifier(identifier: identifier))
        .modifier(OptionalAccessibility(labelKey: a11yLabelKey, value: a11yValue))
    }
}

extension StatusRowView where Action == EmptyView {
    init(
        icon: IconName,
        titleKey: String,
        subtitleKey: String? = nil,
        identifier: String? = nil,
        a11yLabelKey: String? = nil,
        a11yValue: String? = nil,
        @ViewBuilder status: () -> Status
    ) {
        self.init(
            icon: icon,
            titleKey: titleKey,
            subtitleKey: subtitleKey,
            identifier: identifier,
            a11yLabelKey: a11yLabelKey,
            a11yValue: a11yValue,
            status: status,
            action: { EmptyView() }
        )
    }
}

struct OptionalIdentifier: ViewModifier {
    let identifier: String?

    func body(content: Content) -> some View {
        if let identifier {
            content.accessibilityIdentifier(identifier)
        } else {
            content
        }
    }
}

struct OptionalAccessibility: ViewModifier {
    let labelKey: String?
    let value: String?

    func body(content: Content) -> some View {
        if let labelKey {
            content
                .accessibilityLabel(Text(LocalizedStringKey(labelKey)))
                .modifier(OptionalValue(value: value))
        } else {
            content
        }
    }
}

struct OptionalValue: ViewModifier {
    let value: String?

    func body(content: Content) -> some View {
        if let value {
            content.accessibilityValue(Text(verbatim: value))
        } else {
            content
        }
    }
}

enum AgentTone {
    case anthropic, openai, google, moonshot, other

    var color: Color {
        switch self {
        case .anthropic: .agentClaude
        case .openai: .agentCodex
        case .google: .agentGemini
        case .moonshot: .agentKimi
        case .other: .agentOther
        }
    }
}

struct AgentRowView<Trailing: View>: View {
    let nameKey: String
    let initials: String
    let tone: AgentTone
    let detailKey: String
    var identifier: String?
    let trailing: Trailing

    init(
        nameKey: String,
        initials: String,
        tone: AgentTone,
        detailKey: String,
        identifier: String? = nil,
        @ViewBuilder trailing: () -> Trailing
    ) {
        self.nameKey = nameKey
        self.initials = initials
        self.tone = tone
        self.detailKey = detailKey
        self.identifier = identifier
        self.trailing = trailing()
    }

    var body: some View {
        HStack(alignment: .center, spacing: Size.rowGap) {
            Text(verbatim: initials)
                .font(.caption.weight(.heavy))
                .foregroundStyle(Color.previewText)
                .frame(width: Size.agentLogo, height: Size.agentLogo)
                .background(tone.color)
                .clipShape(RoundedRectangle(cornerRadius: Size.agentLogoRadius, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                CopyText(key: nameKey)
                    .font(.antonRowTitle)
                    .foregroundStyle(Color.antText)
                CopyText(key: detailKey)
                    .font(.antonRowSub)
                    .foregroundStyle(Color.antSecondaryText)
                    .padding(.top, Size.rowSubGap)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing
        }
        .padding(Inset.row)
        .accessibilityElement(children: .contain)
        .modifier(OptionalIdentifier(identifier: identifier))
        .accessibilityLabel(Text(LocalizedStringKey(nameKey)))
    }
}

struct SecurityLineView: View {
    let textKey: String
    var neutral: Bool = false
    let identifier: String

    var body: some View {
        HStack(spacing: Size.securityLineGap) {
            IconView(name: neutral ? .lock : .shieldCheck, size: Size.securityIcon)
            CopyText(key: textKey)
        }
        .font(.antonTiny.weight(.semibold))
        .foregroundStyle(neutral ? Color.antSecondaryText : Color.positive)
        .padding(Inset.securityLine)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(neutral ? Color.fill1 : Color.positiveSoft)
        .clipShape(RoundedRectangle(cornerRadius: Radius.sm, style: .continuous))
        .padding(.horizontal, Size.securityLineMargin)
        .padding(.bottom, Size.securityLineBottom)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(identifier)
        .accessibilityLabel(Text(LocalizedStringKey(textKey)))
    }
}

struct CodeBlockView: View {
    let text: String

    var body: some View {
        Text(verbatim: text)
            .font(.antonCode)
            .foregroundStyle(Color.antSecondaryText)
            .textSelection(.enabled)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Inset.code)
            .background(Color.antText.opacity(Size.codeFillOpacity))
            .clipShape(RoundedRectangle(cornerRadius: Size.codeBlockRadius, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: Size.codeBlockRadius, style: .continuous)
                    .strokeBorder(Color.antSeparator, lineWidth: Size.cardBorder)
            }
    }
}

struct ProposalTagView: View {
    var body: some View {
        BadgeView(tone: .warn) {
            CopyText(key: "settings.proposal.tag")
        }
    }
}

struct HorizontalRule: View {
    var body: some View {
        Rectangle()
            .fill(Color.antSeparator)
            .frame(height: Size.hairline)
            .padding(.horizontal, Space.sm)
            .padding(.vertical, Size.securityLineGap)
    }
}
