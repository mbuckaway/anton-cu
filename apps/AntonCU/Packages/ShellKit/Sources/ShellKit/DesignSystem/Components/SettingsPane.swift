//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct SettingsPaneView<Content: View>: View {
    let titleKey: String
    var variant: Int = 0
    let content: Content

    init(titleKey: String, variant: Int = 0, @ViewBuilder content: () -> Content) {
        self.titleKey = titleKey
        self.variant = variant
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Size.settingsPaneGap) {
                IconView(name: .gear, size: Size.securityIcon)
                VariantCopyText(key: titleKey, variant: variant)
            }
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(Color.antSecondaryText)
            .padding(Inset.settingsPaneTitle)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.surfaceSecondary)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Color.antSeparator).frame(height: Size.hairline)
            }
            content
        }
        .background(Color.surface)
        .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.md, style: .continuous)
                .strokeBorder(Color.antSeparator, lineWidth: Size.cardBorder)
        }
    }
}

struct AppSquareMark: View {
    let letter: String
    var body: some View {
        Text(verbatim: letter)
            .font(.system(.caption2, design: .rounded).weight(.heavy))
            .foregroundStyle(Color.previewText)
            .frame(width: Size.previewAppSquare, height: Size.previewAppSquare)
            .background(Color.accent)
            .clipShape(RoundedRectangle(cornerRadius: Size.appSquareRadius, style: .continuous))
            .accessibilityHidden(true)
    }
}
