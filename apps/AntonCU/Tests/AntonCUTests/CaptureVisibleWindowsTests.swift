//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import AppKit
import Foundation
import SwiftUI
import Testing

private enum CaptureRepo {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        while url.path != "/" {
            let marker = "docs/ui-control-registry.json"
            if FileManager.default.fileExists(atPath: url.appendingPathComponent(marker).path) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func swiftFiles(under directory: URL) -> [URL] {
        guard let enumerator = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil) else {
            return []
        }
        return enumerator.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
    }
}

private struct CaptureFixtureView: View {
    var body: some View {
        ZStack {
            Color.white
            Rectangle().fill(Color.black).frame(width: 60, height: 40)
        }
        .frame(width: 160, height: 120)
    }
}

private final class BlankCacheView: NSView {
    override func cacheDisplay(in _: NSRect, to _: NSBitmapImageRep) {
        // Leave the cached bitmap blank so capture exercises the layer fallback.
    }
}

@MainActor
private func makeWindow(contentView: NSView, size: CGSize, background: NSColor = .white) -> NSWindow {
    let window = NSWindow(
        contentRect: NSRect(origin: .zero, size: size),
        styleMask: [.borderless],
        backing: .buffered,
        defer: false
    )
    window.backgroundColor = background
    contentView.frame = NSRect(origin: .zero, size: size)
    window.contentView = contentView
    window.orderFrontRegardless()
    return window
}

@MainActor
struct CaptureVisibleWindowsTests {
    @Test("captures a layer-backed hosting view into scale-aware non-blank PNG data")
    func capturesHostingView() throws {
        let hosting = NSHostingView(rootView: CaptureFixtureView())
        hosting.wantsLayer = true
        let window = makeWindow(contentView: hosting, size: CGSize(width: 160, height: 120))
        defer { window.orderOut(nil) }
        hosting.layoutSubtreeIfNeeded()
        window.displayIfNeeded()

        let data = try #require(WindowCapture.capture(window: window))
        let rep = try #require(NSBitmapImageRep(data: data))

        #expect(rep.pixelsWide >= 160)
        #expect(rep.pixelsHigh >= 120)
        #expect(rep.pixelsWide > 0 && rep.pixelsHigh > 0)
        #expect(!WindowCapture.isBlank(data))
    }

    @Test("composites a solid block view over an opaque background")
    func capturesOpaqueBlockView() throws {
        let block = NSView()
        block.wantsLayer = true
        block.layer?.backgroundColor = NSColor.systemRed.cgColor
        let window = makeWindow(contentView: block, size: CGSize(width: 64, height: 48))
        defer { window.orderOut(nil) }

        let data = try #require(WindowCapture.capture(window: window))
        let rep = try #require(NSBitmapImageRep(data: data))
        let pixel = try #require(rep.colorAt(x: 0, y: 0))

        #expect(rep.pixelsWide >= 64)
        #expect(rep.pixelsHigh >= 48)
        #expect(pixel.alphaComponent == 1)
        #expect(WindowCapture.isBlank(data))
    }

    @Test("falls back to layer rendering when the primary capture is blank")
    func blankFallbackRendersLayer() throws {
        let view = BlankCacheView()
        view.wantsLayer = true
        view.layer?.backgroundColor = NSColor.red.cgColor
        let window = makeWindow(contentView: view, size: CGSize(width: 80, height: 60))
        defer { window.orderOut(nil) }

        let data = try #require(WindowCapture.capture(window: window))
        let rep = try #require(NSBitmapImageRep(data: data))
        let pixel = try #require(
            rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2)?.usingColorSpace(.deviceRGB)
        )

        #expect(rep.pixelsWide >= 80)
        #expect(rep.pixelsHigh >= 60)
        #expect(pixel.redComponent > 0.8)
        #expect(pixel.greenComponent < 0.5)
        #expect(pixel.blueComponent < 0.5)
    }

    @Test("returns the blank primary PNG when no layer exists for the fallback")
    func blankViewWithoutLayer() throws {
        let view = BlankCacheView(frame: NSRect(x: 0, y: 0, width: 80, height: 60))

        #expect(WindowCapture.renderLayer(view) == nil)
        let data = try #require(WindowCapture.capture(view: view))
        let rep = try #require(NSBitmapImageRep(data: data))

        #expect(rep.pixelsWide >= 80)
        #expect(rep.pixelsHigh >= 60)
        #expect(WindowCapture.isBlank(data))
    }

    @Test("returns nil for a zero-size view and reports undecodable data as blank")
    func emptyAndInvalidInputs() {
        let empty = NSView(frame: .zero)

        #expect(WindowCapture.capture(view: empty) == nil)
        #expect(WindowCapture.isBlank(Data([0x00, 0x01, 0x02])))
        #expect(WindowCapture.isBlank(Data()))
    }

    @Test("writes a captured window to disk and fails on an unwritable path")
    func writesCapturedWindow() throws {
        let view = BlankCacheView()
        view.wantsLayer = true
        view.layer?.backgroundColor = NSColor.systemBlue.cgColor
        let window = makeWindow(contentView: view, size: CGSize(width: 64, height: 48))
        defer { window.orderOut(nil) }
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("antoncu-capture-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let target = directory.appendingPathComponent("window.png")

        #expect(WindowCapture.write(window: window, to: target.path))
        let written = try Data(contentsOf: target)
        #expect(NSBitmapImageRep(data: written)?.pixelsWide == 64)
        #expect(!WindowCapture.write(window: window, to: "/nonexistent-antoncu-dir/window.png"))
    }

    @Test("routes multiple captures through the injected seam with numbered targets")
    func multipleTargetNamingThroughSeam() {
        var calls: [String] = []
        var logs: [String] = []
        let targets = [
            AppVerification.CaptureTarget(windowNumber: 31, frame: "frame-31"),
            AppVerification.CaptureTarget(windowNumber: 42, frame: "frame-42"),
        ]

        AppVerification.captureVisibleWindows(
            to: "/tmp/shot.png",
            targets: { targets },
            capture: { number, path in
                calls.append("\(number) \(path)")
                return number == 31
            },
            log: { logs.append($0) }
        )

        #expect(calls == ["31 /tmp/shot-0.png", "42 /tmp/shot-1.png"])
        #expect(logs == [
            "capture: exit 0 window 31 bounds frame-31 target /tmp/shot-0.png",
            "capture: exit 1 window 42 bounds frame-42 target /tmp/shot-1.png",
        ])
    }

    @Test("production sources contain no subprocess capture usage")
    func productionSourcesHaveNoSubprocessCapture() throws {
        let root = CaptureRepo.root()
        let files = [
            root.appendingPathComponent("apps/AntonCU/Sources"),
            root.appendingPathComponent("apps/AntonCU/Packages/ShellKit/Sources"),
        ].flatMap(CaptureRepo.swiftFiles)
        let offenders = try files.filter {
            try String(contentsOf: $0, encoding: .utf8).contains("screencapture")
        }

        #expect(!files.isEmpty)
        #expect(offenders.isEmpty)
    }
}
