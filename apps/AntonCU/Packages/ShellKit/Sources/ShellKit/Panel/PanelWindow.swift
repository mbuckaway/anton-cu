//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import SwiftUI

public enum PanelWindowStyle {
    public static let styleMask: NSWindow.StyleMask = [.borderless, .nonactivatingPanel]
    public static let isFloatingPanel = true
    public static let level: NSWindow.Level = .statusBar
    public static let collectionBehavior: NSWindow.CollectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    public static let hidesOnDeactivate = false
    public static let isReleasedWhenClosed = false
    public static let animationBehavior: NSWindow.AnimationBehavior = .utilityWindow
    public static let visibleFrameMargin: CGFloat = 8
    public static let shrinkBudget: CGFloat = 16
}

public enum PanelGeometry {
    public static func frame(route: Route, statusItemTrailingEdge: CGFloat, visibleFrame: CGRect) -> CGRect {
        let width = route.width
        let height = min(route.height, max(visibleFrame.height - PanelWindowStyle.shrinkBudget, 0))
        let trailing = min(statusItemTrailingEdge - width, visibleFrame.maxX - PanelWindowStyle.visibleFrameMargin)
        let origin = CGPoint(
            x: max(visibleFrame.minX + PanelWindowStyle.visibleFrameMargin, trailing),
            y: visibleFrame.maxY - height
        )
        return CGRect(origin: origin, size: CGSize(width: width, height: height))
    }
}

@MainActor
public final class PanelWindow: NSPanel {
    override public var canBecomeKey: Bool {
        true
    }

    override public var canBecomeMain: Bool {
        false
    }

    public init(route: Route) {
        super.init(
            contentRect: NSRect(x: 0, y: 0, width: route.width, height: route.height),
            styleMask: PanelWindowStyle.styleMask,
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = PanelWindowStyle.isFloatingPanel
        level = PanelWindowStyle.level
        collectionBehavior = PanelWindowStyle.collectionBehavior
        hidesOnDeactivate = PanelWindowStyle.hidesOnDeactivate
        isReleasedWhenClosed = PanelWindowStyle.isReleasedWhenClosed
        animationBehavior = PanelWindowStyle.animationBehavior
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        becomesKeyOnlyIfNeeded = true
    }

    public func anchor(on visibleFrame: CGRect, statusItemTrailingEdge: CGFloat, route: Route) {
        let frame = PanelGeometry.frame(
            route: route,
            statusItemTrailingEdge: statusItemTrailingEdge,
            visibleFrame: visibleFrame
        )
        setFrame(frame, display: false)
    }
}
