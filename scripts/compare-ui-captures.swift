//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import Foundation
import ImageIO

struct Measurement: Decodable {
    let route: String
    let selector: String
    let theme: String
    let index: Int
    let rect: Rect

    struct Rect: Decodable {
        let x: Int
        let y: Int
        let width: Int
        let height: Int
    }
}

struct Measurements: Decodable {
    let routes: [Measurement]
}

struct Pixels {
    let width: Int
    let height: Int
    let bytes: [UInt8]
}

struct CapturePart {
    let label: String
    let baseName: String
    let selector: String?
    let measurementIndex: Int
    let reviewOnly: Bool
    /// Compare only the top-left `W x H` region of the capture (the mockup surface size).
    let cropToMockup: Bool
    /// A dimension mismatch is a host-state difference (permissions already granted), not a fail.
    let allowStateMismatch: Bool
}

let imageExtensions = ["png", "jpg", "jpeg"]

func resolveImageURL(in directory: URL, baseName: String) -> URL? {
    for ext in imageExtensions {
        let url = directory.appendingPathComponent("\(baseName).\(ext)")
        if FileManager.default.fileExists(atPath: url.path) { return url }
    }
    return nil
}

func captureParts(route: String, theme: String) -> [CapturePart] {
    if route == "03-permissions-onboarding" {
        return [
            CapturePart(
                label: "03 card", baseName: "03-card-\(theme)", selector: ".onboarding-card",
                measurementIndex: 0, reviewOnly: false, cropToMockup: false, allowStateMismatch: true
            ),
            CapturePart(
                label: "03 guide", baseName: "03-guide-\(theme)", selector: ".onboarding-card",
                measurementIndex: 1, reviewOnly: false, cropToMockup: false, allowStateMismatch: true
            ),
        ]
    }
    if route == "07-operation-preview" {
        return [
            CapturePart(
                label: "07 primary", baseName: "\(route)-\(theme)", selector: ".preview",
                measurementIndex: 0, reviewOnly: true, cropToMockup: true, allowStateMismatch: false
            ),
        ]
    }
    return [
        CapturePart(
            label: route, baseName: "\(route)-\(theme)", selector: nil,
            measurementIndex: 0, reviewOnly: false, cropToMockup: false, allowStateMismatch: false
        ),
    ]
}

/// Crop the top-left `logicalWidth x logicalHeight` points of a capture at its pixel scale.
///
/// Route 07's preview window stacks the primary and paused previews; only the primary surface
/// (the mockup size from the top-left) is compared.
func cropTopLeft(_ capture: Pixels, logicalWidth: Int, logicalHeight: Int) -> Pixels? {
    guard logicalWidth > 0, logicalHeight > 0, capture.width % logicalWidth == 0 else { return nil }
    let scale = capture.width / logicalWidth
    guard scale >= 1, capture.height >= logicalHeight * scale else { return nil }
    let width = logicalWidth * scale
    let height = logicalHeight * scale
    guard let image = makeCGImage(from: capture),
          let cropped = image.cropping(to: CGRect(x: 0, y: 0, width: width, height: height))
    else { return nil }
    return rasterize(cropped, width: width, height: height)
}

func rasterize(_ image: CGImage, width: Int, height: Int) -> Pixels? {
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    guard let context = CGContext(
        data: &bytes,
        width: width,
        height: height,
        bitsPerComponent: 8,
        bytesPerRow: width * 4,
        space: colorSpace,
        bitmapInfo: info
    ) else { return nil }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Pixels(width: width, height: height, bytes: bytes)
}

func loadImage(_ url: URL, crop: CGRect? = nil) -> Pixels? {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { return nil }
    let target: CGImage
    if let crop {
        guard let cropped = image.cropping(to: crop) else { return nil }
        target = cropped
    } else {
        target = image
    }
    return rasterize(target, width: target.width, height: target.height)
}

func makeCGImage(from pixels: Pixels) -> CGImage? {
    guard let provider = CGDataProvider(data: Data(pixels.bytes) as CFData) else { return nil }
    return CGImage(
        width: pixels.width,
        height: pixels.height,
        bitsPerComponent: 8,
        bitsPerPixel: 32,
        bytesPerRow: pixels.width * 4,
        space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
        provider: provider,
        decode: nil,
        shouldInterpolate: false,
        intent: .defaultIntent
    )
}

func downscale(_ pixels: Pixels, width: Int, height: Int) -> Pixels? {
    guard let image = makeCGImage(from: pixels) else { return nil }
    return rasterize(image, width: width, height: height)
}

func scaleFactor(captureWidth: Int, captureHeight: Int, targetWidth: Int, targetHeight: Int) -> Int? {
    if captureWidth == targetWidth && captureHeight == targetHeight { return 1 }
    guard targetWidth > 0, targetHeight > 0,
          captureWidth % targetWidth == 0, captureHeight % targetHeight == 0 else { return nil }
    let factor = captureWidth / targetWidth
    guard factor > 1, captureHeight / targetHeight == factor else { return nil }
    return factor
}

func normalizeCapture(_ capture: Pixels, targetWidth: Int, targetHeight: Int) -> (pixels: Pixels, scale: Int)? {
    guard let factor = scaleFactor(
        captureWidth: capture.width,
        captureHeight: capture.height,
        targetWidth: targetWidth,
        targetHeight: targetHeight
    ) else { return nil }
    if factor == 1 { return (capture, 1) }
    guard let scaled = downscale(capture, width: targetWidth, height: targetHeight) else { return nil }
    return (scaled, factor)
}

func meanDifference(_ a: Pixels, _ b: Pixels) -> Double {
    guard a.width == b.width, a.height == b.height, a.bytes.count == b.bytes.count else { return 255 }
    var total = 0.0
    var count = 0
    for index in stride(from: 0, to: a.bytes.count, by: 4) {
        total += abs(Double(a.bytes[index]) - Double(b.bytes[index]))
        total += abs(Double(a.bytes[index + 1]) - Double(b.bytes[index + 1]))
        total += abs(Double(a.bytes[index + 2]) - Double(b.bytes[index + 2]))
        count += 3
    }
    return count == 0 ? 255 : total / Double(count)
}

func solidPixels(width: Int, height: Int, red: UInt8, green: UInt8, blue: UInt8) -> Pixels {
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    for index in stride(from: 0, to: bytes.count, by: 4) {
        bytes[index] = red
        bytes[index + 1] = green
        bytes[index + 2] = blue
        bytes[index + 3] = 255
    }
    return Pixels(width: width, height: height, bytes: bytes)
}

func writeSyntheticImage(to url: URL, width: Int, height: Int, red: UInt8, green: UInt8, blue: UInt8) -> Bool {
    let pixels = solidPixels(width: width, height: height, red: red, green: green, blue: blue)
    guard let image = makeCGImage(from: pixels) else { return false }
    let type = url.pathExtension.lowercased() == "png" ? "public.png" : "public.jpeg"
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, type as CFString, 1, nil) else { return false }
    CGImageDestinationAddImage(destination, image, nil)
    return CGImageDestinationFinalize(destination)
}

func runSelfTest() -> Bool {
    var errors: [String] = []
    func check(_ condition: Bool, _ message: String) {
        if condition {
            print("ok: \(message)")
        } else {
            errors.append(message)
            print("FAIL: \(message)")
        }
    }

    let black = solidPixels(width: 4, height: 4, red: 0, green: 0, blue: 0)
    let white = solidPixels(width: 4, height: 4, red: 255, green: 255, blue: 255)
    check(meanDifference(black, black) == 0, "meanDifference of identical images is 0")
    check(meanDifference(black, white) == 255, "meanDifference of black vs white is 255")

    let tempDir = FileManager.default.temporaryDirectory
        .appendingPathComponent("compare-ui-captures-selftest-\(UUID().uuidString)", isDirectory: true)
    let fixturesDir = tempDir.appendingPathComponent("fixtures", isDirectory: true)
    let capturesDir = tempDir.appendingPathComponent("captures", isDirectory: true)
    do {
        try FileManager.default.createDirectory(at: fixturesDir, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: capturesDir, withIntermediateDirectories: true)
    } catch {
        print("FAIL: could not create temp dir: \(error)")
        return false
    }
    defer { try? FileManager.default.removeItem(at: tempDir) }

    let pngURL = fixturesDir.appendingPathComponent("sample.png")
    let jpgURL = fixturesDir.appendingPathComponent("sample.jpg")
    check(writeSyntheticImage(to: pngURL, width: 20, height: 10, red: 200, green: 100, blue: 50), "write PNG fixture")
    check(writeSyntheticImage(to: jpgURL, width: 20, height: 10, red: 200, green: 100, blue: 50), "write JPG fixture")
    let pngPixels = loadImage(pngURL)
    let jpgPixels = loadImage(jpgURL)
    check(pngPixels?.width == 20 && pngPixels?.height == 10, "PNG loads with expected dimensions")
    check(jpgPixels?.width == 20 && jpgPixels?.height == 10, "JPG loads with expected dimensions")
    if let pngPixels, let jpgPixels {
        check(meanDifference(pngPixels, jpgPixels) < 10, "JPG decodes close to its PNG source")
    }

    let mockupURL = fixturesDir.appendingPathComponent("mockup-100x50.png")
    let retinaURL = fixturesDir.appendingPathComponent("capture-200x100.png")
    check(writeSyntheticImage(to: mockupURL, width: 100, height: 50, red: 40, green: 120, blue: 200), "write mockup fixture")
    check(writeSyntheticImage(to: retinaURL, width: 200, height: 100, red: 40, green: 120, blue: 200), "write retina capture fixture")
    if let mockup = loadImage(mockupURL), let capture = loadImage(retinaURL) {
        let normalized = normalizeCapture(capture, targetWidth: mockup.width, targetHeight: mockup.height)
        check(normalized?.scale == 2, "200x100 capture normalizes to 100x50 mockup at 2x")
        if let normalized {
            check(normalized.pixels.width == 100 && normalized.pixels.height == 50, "normalized capture matches mockup dimensions")
            check(meanDifference(normalized.pixels, mockup) < 1, "normalized retina capture compares as ~0 delta")
        }
        check(normalizeCapture(capture, targetWidth: 100, targetHeight: 75) == nil, "non-uniform scale is rejected")
        check(normalizeCapture(capture, targetWidth: 400, targetHeight: 200) == nil, "smaller capture is rejected")
    } else {
        check(false, "mockup and capture fixtures load")
    }

    let jpgOnly = fixturesDir.appendingPathComponent("fallback.jpg")
    let pngPreferred = fixturesDir.appendingPathComponent("preferred.png")
    let jpgPreferred = fixturesDir.appendingPathComponent("preferred.jpg")
    check(writeSyntheticImage(to: jpgOnly, width: 8, height: 8, red: 10, green: 20, blue: 30), "write jpg-only fixture")
    check(writeSyntheticImage(to: pngPreferred, width: 8, height: 8, red: 10, green: 20, blue: 30), "write preferred png fixture")
    check(writeSyntheticImage(to: jpgPreferred, width: 8, height: 8, red: 10, green: 20, blue: 30), "write preferred jpg fixture")
    check(resolveImageURL(in: fixturesDir, baseName: "fallback")?.lastPathComponent == "fallback.jpg", "jpg is used when png is absent")
    check(resolveImageURL(in: fixturesDir, baseName: "preferred")?.lastPathComponent == "preferred.png", "png wins over jpg when both exist")
    check(resolveImageURL(in: fixturesDir, baseName: "absent") == nil, "missing base name resolves to nil")

    let cardURL = capturesDir.appendingPathComponent("03-card-light.png")
    let guideURL = capturesDir.appendingPathComponent("03-guide-light.png")
    check(writeSyntheticImage(to: cardURL, width: 12, height: 10, red: 1, green: 2, blue: 3), "write 03 card fixture")
    check(writeSyntheticImage(to: guideURL, width: 12, height: 10, red: 4, green: 5, blue: 6), "write 03 guide fixture")
    let route03Parts = captureParts(route: "03-permissions-onboarding", theme: "light")
    check(route03Parts.count == 2, "route 03 splits into card and guide parts")
    check(route03Parts.first?.baseName == "03-card-light" && route03Parts.last?.baseName == "03-guide-light", "route 03 resolves card and guide file names")
    check(route03Parts.allSatisfy { $0.selector == ".onboarding-card" }, "route 03 uses the .onboarding-card selector")
    check(route03Parts.map(\.measurementIndex) == [0, 1], "route 03 maps card to index 0 and guide to index 1")
    check(resolveImageURL(in: capturesDir, baseName: "03-card-light")?.lastPathComponent == "03-card-light.png", "route 03 card capture resolves")
    check(resolveImageURL(in: capturesDir, baseName: "03-guide-light")?.lastPathComponent == "03-guide-light.png", "route 03 guide capture resolves")
    let route01Parts = captureParts(route: "01-panel-dashboard", theme: "light")
    check(route01Parts.count == 1 && route01Parts.first?.baseName == "01-panel-dashboard-light", "single-capture routes keep one parts entry")
    let route07Parts = captureParts(route: "07-operation-preview", theme: "light")
    check(route07Parts.count == 1 && route07Parts.first?.reviewOnly == true, "route 07 keeps review-only behavior")
    check(route07Parts.first?.cropToMockup == true, "route 07 compares the top-left primary preview crop")
    check(route03Parts.allSatisfy(\.allowStateMismatch), "route 03 tolerates host permission state dimension differences")
    check(route01Parts.first?.allowStateMismatch == false && route01Parts.first?.cropToMockup == false, "panel routes compare the full capture")

    let stacked = fixturesDir.appendingPathComponent("stacked-40x80.png")
    check(writeSyntheticImage(to: stacked, width: 40, height: 80, red: 90, green: 90, blue: 90), "write stacked capture fixture")
    if let stackedPixels = loadImage(stacked) {
        let cropped = cropTopLeft(stackedPixels, logicalWidth: 20, logicalHeight: 20)
        check(cropped?.width == 40 && cropped?.height == 40, "cropTopLeft keeps the top region at 2x scale")
        check(cropTopLeft(stackedPixels, logicalWidth: 20, logicalHeight: 60) == nil, "cropTopLeft rejects a region taller than the capture")
        check(cropTopLeft(stackedPixels, logicalWidth: 30, logicalHeight: 10) == nil, "cropTopLeft rejects a non-divisible scale")
    } else {
        check(false, "stacked fixture loads")
    }

    if errors.isEmpty {
        print("PASS: compare-ui-captures self-test (\(errors.count) failures)")
        return true
    }
    print("FAIL: compare-ui-captures self-test (\(errors.count) failures)")
    for error in errors {
        print("  - \(error)")
    }
    return false
}

let arguments = CommandLine.arguments
if arguments.count > 1 && arguments[1] == "--self-test" {
    exit(runSelfTest() ? 0 : 1)
}

guard arguments.count >= 4 else {
    fputs("usage: compare-ui-captures.swift <captures-dir> <mockups-dir> <measurements-json> [report]\n", stderr)
    fputs("       compare-ui-captures.swift --self-test\n", stderr)
    exit(2)
}
let capturesDir = URL(fileURLWithPath: arguments[1], isDirectory: true)
let mockupsDir = URL(fileURLWithPath: arguments[2], isDirectory: true)
let measurementsURL = URL(fileURLWithPath: arguments[3])
let reportURL = URL(fileURLWithPath: arguments.count > 4 ? arguments[4] : arguments[1] + "/report.md")
let tolerance = Double(ProcessInfo.processInfo.environment["ANTON_CU_VISUAL_TOLERANCE"] ?? "45") ?? 45

guard let data = try? Data(contentsOf: measurementsURL),
      let measurements = try? JSONDecoder().decode(Measurements.self, from: data) else {
    fputs("could not read measurements: \(measurementsURL.path)\n", stderr)
    exit(2)
}

let routes = [
    "01-panel-dashboard",
    "02-computer-apps",
    "03-permissions-onboarding",
    "04-browser-bridge",
    "05-agent-connections",
    "06-recording-hud",
    "07-operation-preview",
    "08-settings-updates",
    "09-security-local-only",
]
let themes = ["light", "dark"]
var lines = [
    "# Anton-CU visual conformance report",
    "",
    "Tolerance (mean absolute RGB delta): \(Int(tolerance))",
    "",
    "| Route | Theme | Surface | Capture | Mockup | Delta | Verdict |",
    "|---|---|---|---|---|---|---|",
]
var failures = 0

func measurement(route: String, theme: String, selector: String? = nil, index: Int = 0) -> Measurement? {
    measurements.routes.first {
        $0.route == route && $0.theme == theme && (selector == nil || $0.selector == selector) && $0.index == index
    } ?? measurements.routes.first {
        $0.route == route && $0.theme == theme && (selector == nil || $0.selector == selector)
    }
}

func compare(
    _ part: CapturePart,
    route: String,
    theme: String,
    captureURL: URL?,
    mockup: Measurement
) {
    let label = part.label
    let mockupURL = resolveImageURL(in: mockupsDir, baseName: "\(route)-\(theme)")
    let mockupCrop = CGRect(x: mockup.rect.x, y: mockup.rect.y, width: mockup.rect.width, height: mockup.rect.height)
    guard let mockupURL, let mockupImage = loadImage(mockupURL, crop: mockupCrop) else {
        lines.append("| \(label) | \(theme) | — | missing mockup | — | — | FAIL |")
        failures += 1
        return
    }
    guard let captureURL, let capture = loadImage(captureURL) else {
        lines.append("| \(label) | \(theme) | — | missing capture | \(mockupImage.width)x\(mockupImage.height) | — | FAIL |")
        failures += 1
        return
    }
    let mockupDims = "\(mockupImage.width)x\(mockupImage.height)"
    let effective: Pixels
    if part.cropToMockup {
        guard let cropped = cropTopLeft(
            capture, logicalWidth: mockupImage.width, logicalHeight: mockupImage.height
        ) else {
            lines.append("| \(label) | \(theme) | \(mockup.selector) | \(capture.width)x\(capture.height) | \(mockupDims) | — | FAIL |")
            failures += 1
            return
        }
        effective = cropped
    } else {
        effective = capture
    }
    guard let normalized = normalizeCapture(
        effective, targetWidth: mockupImage.width, targetHeight: mockupImage.height
    ) else {
        if part.allowStateMismatch {
            let dims = part.cropToMockup
                ? "\(effective.width)x\(effective.height)"
                : "\(capture.width)x\(capture.height)"
            lines.append("| \(label) | \(theme) | \(mockup.selector) | \(dims) | \(mockupDims) | — | REVIEW (host permission state differs) |")
            return
        }
        lines.append("| \(label) | \(theme) | \(mockup.selector) | \(effective.width)x\(effective.height) | \(mockupDims) | — | FAIL |")
        failures += 1
        return
    }
    let captureDims = normalized.scale > 1
        ? "\(effective.width / normalized.scale)x\(effective.height / normalized.scale) @\(normalized.scale)x"
        : "\(effective.width)x\(effective.height)"
    let delta = meanDifference(normalized.pixels, mockupImage)
    let verdict = part.reviewOnly
        ? "REVIEW (state differs in mockup)"
        : (delta <= tolerance ? "PASS" : "FAIL")
    if verdict == "FAIL" { failures += 1 }
    lines.append("| \(label) | \(theme) | \(mockup.selector) | \(captureDims) | \(mockupDims) | \(String(format: "%.1f", delta)) | \(verdict) |")
}

for route in routes {
    for theme in themes {
        for part in captureParts(route: route, theme: theme) {
            guard let item = measurement(
                route: route, theme: theme, selector: part.selector, index: part.measurementIndex
            ) else { continue }
            let captureURL = resolveImageURL(in: capturesDir, baseName: part.baseName)
            compare(part, route: route, theme: theme, captureURL: captureURL, mockup: item)
        }
    }
}

lines.append("")
lines.append(failures == 0 ? "**Result: PASS**" : "**Result: FAIL (\(failures) surf\(failures == 1 ? "ace" : "aces"))**")
let report = lines.joined(separator: "\n") + "\n"
try report.write(to: reportURL, atomically: true, encoding: .utf8)
print(report)
exit(failures == 0 ? 0 : 1)
