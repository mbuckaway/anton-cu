//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import SwiftUI

/// The frozen non-activating panel style (UI-GEOMETRY.md §5, UI-BEHAVIOUR.md §2.2).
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

/// Panel geometry: top edge anchored at the visible frame's top, trailing edge on the status item.
public enum PanelGeometry {
    public static func frame(route: Route, statusItemTrailingEdge: CGFloat, visibleFrame: CGRect) -> CGRect {
        let width = route.width
        let maxHeight = max(visibleFrame.height - PanelWindowStyle.shrinkBudget, 0)
        let height = min(route.height, maxHeight)
        let trailingX = min(statusItemTrailingEdge - width, visibleFrame.maxX - PanelWindowStyle.visibleFrameMargin)
        let originX = max(visibleFrame.minX + PanelWindowStyle.visibleFrameMargin, trailingX)
        let originY = visibleFrame.maxY - height
        return CGRect(x: originX, y: originY, width: width, height: height)
    }
}

/// The self-sizing, non-activating panel host.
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
