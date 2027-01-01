//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import Testing

@MainActor
private final class RecordingDragWindow: NSWindow {
    var orderBackCalls = 0
    var orderFrontCalls = 0
    var forcedVisible = false

    override var isVisible: Bool {
        forcedVisible
    }

    override func orderBack(_: Any?) {
        orderBackCalls += 1
    }

    override func orderFrontRegardless() {
        orderFrontCalls += 1
    }
}

@MainActor
struct AppDragSourceViewTests {
    private let bundleURL = URL(fileURLWithPath: "/Applications/AntonCU.app", isDirectory: true)

    @Test("offers the app bundle file URL as the pasteboard item")
    func pasteboardItemCarriesBundleFileURL() {
        let item = AppDragSourceView.pasteboardItem(bundleURL: bundleURL)

        #expect(item.string(forType: .fileURL) == bundleURL.absoluteString)
        #expect(AppDragSourceView.defaultBundleURL == Bundle.main.bundleURL)
    }

    @Test("renders the app icon at 48 by 48 points")
    func iconImageUsesFortyEightPointDesignChoice() {
        let image = AppDragSourceView.iconImage(bundleURL: bundleURL)

        #expect(AppDragSourceView.iconSize == 48)
        #expect(image.size == CGSize(width: 48, height: 48))
    }

    @Test("scales the app icon to a caller-supplied size")
    func iconImageHonorsInjectedSize() {
        let image = AppDragSourceView.iconImage(bundleURL: bundleURL, size: 24)

        #expect(image.size == CGSize(width: 24, height: 24))
    }

    @Test("builds a 48 by 48 dragging item carrying the bundle file URL")
    func draggingItemCarriesFileURLAndFrame() throws {
        let view = AppDragSourceView(bundleURL: bundleURL)

        let item = view.makeDraggingItem()

        #expect(item.draggingFrame == CGRect(x: 0, y: 0, width: 48, height: 48))
        let pasteboardItem = try #require(item.item as? NSPasteboardItem)
        #expect(pasteboardItem.string(forType: .fileURL) == bundleURL.absoluteString)
    }

    @Test("allows copy, link and generic drag operations", arguments: [
        NSDraggingContext.withinApplication,
        NSDraggingContext.outsideApplication,
    ])
    func dragMaskAllowsCopyLinkGeneric(context: NSDraggingContext) {
        #expect(AppDragSourceView.dragMask == [.copy, .link, .generic])
        #expect(AppDragSourceView.sourceOperationMask(for: context) == [.copy, .link, .generic])
    }

    @Test("never lets a drag move the guide panel window")
    func mouseDownCannotMoveWindow() {
        let view = AppDragSourceView(bundleURL: bundleURL)

        #expect(view.mouseDownCanMoveWindow == false)
    }

    @Test("makes the window mouse-transparent and orders it back during a drag, then restores it")
    func dragWindowPassThroughRestoresState() {
        let window = RecordingDragWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.ignoresMouseEvents = false
        window.forcedVisible = true
        let view = AppDragSourceView(bundleURL: bundleURL)

        view.beginWindowPassThrough(in: window)
        #expect(window.ignoresMouseEvents)
        #expect(window.orderBackCalls == 1)
        #expect(view.isWindowPassThroughActive)

        view.restoreWindowAfterDrag(in: window)
        #expect(!window.ignoresMouseEvents)
        #expect(window.orderFrontCalls == 1)
        #expect(!view.isWindowPassThroughActive)
    }

    @Test("does not order a hidden window to the front on restore")
    func dragWindowPassThroughKeepsHiddenWindowHidden() {
        let window = RecordingDragWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.forcedVisible = false
        let view = AppDragSourceView(bundleURL: bundleURL)

        view.beginWindowPassThrough(in: window)
        view.restoreWindowAfterDrag(in: window)

        #expect(!window.ignoresMouseEvents)
        #expect(window.orderFrontCalls == 0)
        #expect(!view.isWindowPassThroughActive)
    }

    @Test("ignores pass-through calls without a window or without an active drag")
    func dragWindowPassThroughHandlesMissingState() {
        let view = AppDragSourceView(bundleURL: bundleURL)
        let window = RecordingDragWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )

        view.beginWindowPassThrough(in: nil)
        #expect(!view.isWindowPassThroughActive)
        view.restoreWindowAfterDrag(in: window)
        #expect(window.orderFrontCalls == 0)
        #expect(window.orderBackCalls == 0)
    }

    @Test("enters pass-through only once while a drag is active")
    func dragWindowPassThroughIsIdempotent() {
        let window = RecordingDragWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.forcedVisible = true
        let view = AppDragSourceView(bundleURL: bundleURL)

        view.beginWindowPassThrough(in: window)
        view.beginWindowPassThrough(in: window)

        #expect(window.orderBackCalls == 1)
        #expect(view.isWindowPassThroughActive)
    }

    @Test("shows the drag affordance only below macOS 27.3")
    func dragAffordanceOnlyBelow27_3() {
        #expect(AppDragSourceView.showsDragAffordance(variant: .legacyAccessibility))
        #expect(!AppDragSourceView.showsDragAffordance(variant: .systemAppProtectionOverride))
    }

    @Test("draws the app icon into the view bounds")
    func drawRendersTheAppIcon() throws {
        let rep = try #require(NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: 48, pixelsHigh: 48, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0
        ))
        let context = try #require(NSGraphicsContext(bitmapImageRep: rep))
        let view = AppDragSourceView(bundleURL: bundleURL)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        view.draw(view.bounds)
        NSGraphicsContext.restoreGraphicsState()

        #expect(view.intrinsicContentSize == NSSize(width: 48, height: 48))
        #expect(rep.size == NSSize(width: 48, height: 48))
    }

    @Test("restore clears pass-through when the window has gone away")
    func restoreWithMissingWindowClearsState() {
        let window = RecordingDragWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        let view = AppDragSourceView(bundleURL: bundleURL)
        view.beginWindowPassThrough(in: window)

        view.restoreWindowAfterDrag(in: nil)

        #expect(!view.isWindowPassThroughActive)
        #expect(window.ignoresMouseEvents)
    }

    @Test("delegates the dragging session mask and pass-through hooks")
    func draggingSessionProtocolHooks() {
        let session = NSDraggingSession()
        let view = AppDragSourceView(bundleURL: bundleURL)

        #expect(view.draggingSession(session, sourceOperationMaskFor: .outsideApplication) == [.copy, .link, .generic])
        view.draggingSession(session, willBeginAt: .zero)
        view.draggingSession(session, endedAt: .zero, operation: [])
        #expect(!view.isWindowPassThroughActive)
    }

    @Test("the representable defaults to the 48 point icon size")
    func representableDefaultsToDesignSize() {
        let representable = AppIconDragView()

        #expect(representable.size == 48)
    }
}
