//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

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
