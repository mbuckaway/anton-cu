//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct DialogOverlay<Content: View, Footer: View>: View {
    let titleKey: String
    let identifier: String
    @ViewBuilder let content: Content
    @ViewBuilder let footer: Footer

    var body: some View {
        ZStack {
            Color.scrim
                .ignoresSafeArea()
            VStack(alignment: .leading, spacing: 0) {
                CopyText(key: titleKey)
                    .font(.antonDialogTitle)
                    .foregroundStyle(Color.antText)
                VStack(alignment: .leading, spacing: Space.sm) {
                    content
                }
                .padding(.top, Size.dialogTitleGap)
                HStack(spacing: Size.dialogFooterGap) {
                    Spacer(minLength: 0)
                    footer
                }
                .padding(.top, Size.dialogFooterTop)
            }
            .padding(Inset.dialog)
            .frame(width: Size.dialogWidth, alignment: .leading)
            .background(Color.surface)
            .clipShape(RoundedRectangle(cornerRadius: Radius.lg, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: Radius.lg, style: .continuous)
                    .strokeBorder(Color.antSeparator, lineWidth: Size.cardBorder)
            }
            .shadow(color: Color.shadowDialog, radius: Shadow.dialogRadius, y: Shadow.dialogY)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(identifier)
            .accessibilityLabel(Text(LocalizedStringKey(titleKey)))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
