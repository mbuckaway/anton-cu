//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics

/// The status card reuses the 420 pt dashboard width and the 8 pt visible-frame clamp.
enum StatusPanelLayout {
    static let cardWidth: CGFloat = 420
    static let cardHeight: CGFloat = 176
    static let visibleFrameMargin: CGFloat = 8

    static func frame(visibleFrame: CGRect) -> CGRect {
        let trailingX = visibleFrame.maxX - cardWidth - visibleFrameMargin
        let clampedX = max(visibleFrame.minX + visibleFrameMargin, trailingX)
        let topY = visibleFrame.maxY - cardHeight
        return CGRect(x: clampedX, y: topY, width: cardWidth, height: cardHeight)
    }
}

enum StatusText {
    static func connected(runtimeVersion: String, appCount: Int) -> String {
        let noun = appCount == 1 ? "app" : "apps"
        return "Connected · runtime \(runtimeVersion) · \(appCount) \(noun)"
    }
}
