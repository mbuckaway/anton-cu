//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct AntonPanelBackground: ViewModifier {
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorSchemeContrast) private var contrast
    let radius: CGFloat

    private var shape: RoundedRectangle {
        RoundedRectangle(cornerRadius: radius, style: .continuous)
    }

    @ViewBuilder
    private var backgroundFill: some View {
        if reduceTransparency {
            Color.surface
        } else {
            #if compiler(>=6.2)
                if #available(macOS 26.0, *) {
                    Color.clear.glassEffect(.regular, in: .rect(cornerRadius: radius))
                } else {
                    Color.clear.background(.regularMaterial, in: shape)
                }
            #else
                Color.clear.background(.regularMaterial, in: shape)
            #endif
        }
    }

    func body(content: Content) -> some View {
        content.background {
            backgroundFill
        }
        .overlay {
            shape.strokeBorder(
                contrast == .increased ? Color.antSeparator : Color.glassBorder,
                lineWidth: contrast == .increased ? 1 : 1
            )
        }
        .clipShape(shape)
    }
}

extension View {
    func antonPanelBackground(radius: CGFloat = Radius.lg) -> some View {
        modifier(AntonPanelBackground(radius: radius))
    }
}
