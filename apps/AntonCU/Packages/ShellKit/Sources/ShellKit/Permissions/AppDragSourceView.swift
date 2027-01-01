//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

@MainActor
final class AppDragSourceView: NSView, NSDraggingSource {
    static let defaultBundleURL = Bundle.main.bundleURL
    static let iconSize: CGFloat = 48
    static let dragMask: NSDragOperation = [.copy, .link, .generic]

    let bundleURL: URL
    private(set) var isWindowPassThroughActive = false
    private var savedIgnoresMouseEvents = false
    private var savedWindowVisible = false

    init(bundleURL: URL = AppDragSourceView.defaultBundleURL) {
        self.bundleURL = bundleURL
        super.init(frame: NSRect(x: 0, y: 0, width: Self.iconSize, height: Self.iconSize))
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) {
        nil
    }

    override var mouseDownCanMoveWindow: Bool {
        false
    }

    override var intrinsicContentSize: NSSize {
        NSSize(width: Self.iconSize, height: Self.iconSize)
    }

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        Self.iconImage(bundleURL: bundleURL, size: min(bounds.width, bounds.height))
            .draw(in: bounds)
    }

    static func showsDragAffordance(variant: GuideVariant) -> Bool {
        variant == .legacyAccessibility
    }

    static func sourceOperationMask(for _: NSDraggingContext) -> NSDragOperation {
        dragMask
    }

    static func pasteboardItem(bundleURL: URL) -> NSPasteboardItem {
        let item = NSPasteboardItem()
        item.setString(bundleURL.absoluteString, forType: .fileURL)
        return item
    }

    static func iconImage(bundleURL: URL = AppDragSourceView.defaultBundleURL, size: CGFloat = iconSize) -> NSImage {
        let image = NSWorkspace.shared.icon(forFile: bundleURL.path)
        image.size = NSSize(width: size, height: size)
        return image
    }

    func makeDraggingItem() -> NSDraggingItem {
        let item = NSDraggingItem(pasteboardWriter: Self.pasteboardItem(bundleURL: bundleURL))
        let image = Self.iconImage(bundleURL: bundleURL)
        item.setDraggingFrame(
            NSRect(x: 0, y: 0, width: Self.iconSize, height: Self.iconSize),
            contents: image
        )
        return item
    }

    override func mouseDown(with event: NSEvent) {
        beginDraggingSession(with: [makeDraggingItem()], event: event, source: self)
    }

    func beginWindowPassThrough(in window: NSWindow?) {
        guard !isWindowPassThroughActive, let window else { return }
        savedIgnoresMouseEvents = window.ignoresMouseEvents
        savedWindowVisible = window.isVisible
        window.ignoresMouseEvents = true
        window.orderBack(nil)
        isWindowPassThroughActive = true
    }

    func restoreWindowAfterDrag(in window: NSWindow?) {
        guard isWindowPassThroughActive else { return }
        guard let window else {
            isWindowPassThroughActive = false
            return
        }
        window.ignoresMouseEvents = savedIgnoresMouseEvents
        if savedWindowVisible {
            window.orderFrontRegardless()
        }
        isWindowPassThroughActive = false
    }

    // MARK: NSDraggingSource

    func draggingSession(
        _: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext
    ) -> NSDragOperation {
        Self.sourceOperationMask(for: context)
    }

    func draggingSession(_: NSDraggingSession, willBeginAt _: NSPoint) {
        beginWindowPassThrough(in: window)
    }

    func draggingSession(_: NSDraggingSession, endedAt _: NSPoint, operation _: NSDragOperation) {
        restoreWindowAfterDrag(in: window)
    }
}

struct AppIconDragView: NSViewRepresentable {
    var size: CGFloat = AppDragSourceView.iconSize

    func makeNSView(context _: Context) -> AppDragSourceView {
        AppDragSourceView()
    }

    func updateNSView(_ nsView: AppDragSourceView, context _: Context) {
        nsView.frame = NSRect(x: 0, y: 0, width: size, height: size)
    }
}
