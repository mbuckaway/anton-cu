//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

public enum AntonMarkAsset {
    /// The template Anton mark for the menu-bar status item.
    public static var templateImage: NSImage? {
        guard let image = loadImage() else { return nil }
        image.isTemplate = true
        return image
    }

    private static func loadImage() -> NSImage? {
        // The status item loads the plain PNG resource (with its @2x sibling) rather than an
        // asset-catalog lookup, so it resolves under SwiftPM and on every supported macOS version.
        let templateURL = Bundle.module.url(forResource: "AntonMarkTemplate", withExtension: "png")
        if let templateURL, let image = NSImage(contentsOf: templateURL) {
            return image
        }
        return Bundle.module.image(forResource: "AntonMark")
    }
}

struct AntonMarkView: View {
    var height: CGFloat = 16
    var monochrome = false

    var body: some View {
        Image("AntonMark", bundle: .module)
            .renderingMode(monochrome ? .template : .original)
            .resizable()
            .scaledToFit()
            .frame(width: (height * 40 / 26).rounded(), height: height)
            .accessibilityHidden(true)
    }
}

struct AntonMarkTile: View {
    var size: CGFloat
    var radius: CGFloat
    var monochrome = true

    var body: some View {
        AntonMarkView(height: (size * 0.5).rounded(), monochrome: monochrome)
            .foregroundStyle(Color.onAccent)
            .frame(width: size, height: size)
            .background(
                LinearGradient(
                    colors: [Color.accent, Color.logoGradientEnd],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                ),
                in: RoundedRectangle(cornerRadius: radius, style: .continuous)
            )
            .accessibilityHidden(true)
    }
}
