//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import OSLog

private let captureLogger = Logger(
    subsystem: Bundle.main.bundleIdentifier ?? "io.github.mbuckaway.anton-cu",
    category: "launch-agent"
)

@MainActor
enum WindowCapture {
    static func capture(window: NSWindow) -> Data? {
        guard let view = window.contentView else { return nil }
        return capture(view: view)
    }

    /// Capture the view as PNG data.
    ///
    /// Layer-backed hosting views (every SwiftUI surface) render faithfully only through
    /// `CALayer.render(in:)`; `cacheDisplay` drops the layer-drawn background and text, so the
    /// layer path is preferred and `cacheDisplay` is the non-layer fallback.
    static func capture(view: NSView) -> Data? {
        guard view.bounds.width > 0, view.bounds.height > 0 else { return nil }
        let layerRender = renderLayer(view)
        if let layerRender, !isBlank(layerRender) {
            return layerRender
        }
        let cached = renderPrimary(view)
        if let cached, !isBlank(cached) {
            return cached
        }
        return layerRender ?? cached
    }

    static func renderPrimary(_ view: NSView) -> Data? {
        view.layoutSubtreeIfNeeded()
        guard let cached = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return nil }
        view.cacheDisplay(in: view.bounds, to: cached)
        return flatten(cached, background: opaqueBackground(for: view))
    }

    static func renderLayer(_ view: NSView) -> Data? {
        guard let layer = view.layer else { return nil }
        let size = view.bounds.size
        guard size.width > 0, size.height > 0 else { return nil }
        let scale = view.window?.backingScaleFactor ?? 1
        let width = Int((size.width * scale).rounded(.up))
        let height = Int((size.height * scale).rounded(.up))
        guard let canvas = bitmap(width: width, height: height),
              let context = NSGraphicsContext(bitmapImageRep: canvas)
        else { return nil }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        defer { NSGraphicsContext.restoreGraphicsState() }
        let cgContext = context.cgContext
        view.effectiveAppearance.performAsCurrentDrawingAppearance {
            opaqueBackground(for: view).setFill()
            cgContext.fill(CGRect(x: 0, y: 0, width: width, height: height))
            cgContext.saveGState()
            // The bitmap context is bottom-left origin; layer geometry is top-left, so flip
            // vertically and scale by the backing factor before rendering the layer tree.
            cgContext.translateBy(x: 0, y: CGFloat(height))
            cgContext.scaleBy(x: scale, y: -scale)
            layer.render(in: cgContext)
            cgContext.restoreGState()
        }
        return canvas.representation(using: .png, properties: [:])
    }

    static func isBlank(_ data: Data) -> Bool {
        guard let rep = NSBitmapImageRep(data: data),
              rep.bitsPerSample == 8,
              !rep.isPlanar,
              let pixels = rep.bitmapData
        else { return true }
        let width = rep.pixelsWide
        let height = rep.pixelsHigh
        guard width > 0, height > 0 else { return true }
        let channels = rep.samplesPerPixel
        let pixelStride = rep.bitsPerPixel / 8
        guard channels > 0, pixelStride >= channels else { return true }
        let firstPixel = (0 ..< channels).map { pixels[$0] }
        let rowBytes = rep.bytesPerRow
        for y in 0 ..< height {
            let row = pixels.advanced(by: y * rowBytes)
            for x in 0 ..< width {
                let pixel = row.advanced(by: x * pixelStride)
                for channel in 0 ..< channels where pixel[channel] != firstPixel[channel] {
                    return false
                }
            }
        }
        return true
    }

    static func write(window: NSWindow, to path: String) -> Bool {
        guard let data = capture(window: window) else {
            log("capture: window \(window.windowNumber) produced no image")
            return false
        }
        do {
            try data.write(to: URL(fileURLWithPath: path), options: .atomic)
            return true
        } catch {
            log("capture: write to \(path) failed: \(error.localizedDescription)")
            return false
        }
    }

    private static func flatten(_ source: NSBitmapImageRep, background: NSColor) -> Data? {
        guard let image = source.cgImage,
              let canvas = bitmap(width: source.pixelsWide, height: source.pixelsHigh),
              let context = NSGraphicsContext(bitmapImageRep: canvas)
        else { return nil }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        defer { NSGraphicsContext.restoreGraphicsState() }
        let rect = CGRect(x: 0, y: 0, width: source.pixelsWide, height: source.pixelsHigh)
        background.setFill()
        context.cgContext.fill(rect)
        context.cgContext.draw(image, in: rect)
        return canvas.representation(using: .png, properties: [:])
    }

    private static func bitmap(width: Int, height: Int) -> NSBitmapImageRep? {
        guard width > 0, height > 0 else { return nil }
        return NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: width,
            pixelsHigh: height,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0
        )
    }

    private static func opaqueBackground(for view: NSView) -> NSColor {
        let base = view.window?.backgroundColor ?? .windowBackgroundColor
        if base.alphaComponent == 0 {
            return .windowBackgroundColor.withAlphaComponent(1)
        }
        return base.withAlphaComponent(1)
    }

    private static func log(_ message: String) {
        captureLogger.error("\(message, privacy: .public)")
    }
}
