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
    let width = target.width
    let height = target.height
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
    context.draw(target, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Pixels(width: width, height: height, bytes: bytes)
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

let arguments = CommandLine.arguments
guard arguments.count >= 4 else {
    fputs("usage: compare-ui-captures.swift <captures-dir> <mockups-dir> <measurements-json> [report]\n", stderr)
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
    _ label: String,
    route: String,
    theme: String,
    captureURL: URL,
    captureCrop: CGRect?,
    mockup: Measurement,
    reviewOnly: Bool = false
) {
    guard let mockupImage = loadImage(mockupsDir.appendingPathComponent("\(route)-\(theme).png"),
                                     crop: CGRect(x: mockup.rect.x, y: mockup.rect.y, width: mockup.rect.width, height: mockup.rect.height)) else {
        lines.append("| \(label) | \(theme) | — | missing mockup | — | — | FAIL |")
        failures += 1
        return
    }
    guard let capture = loadImage(captureURL, crop: captureCrop) else {
        lines.append("| \(label) | \(theme) | — | missing capture | \(mockup.rect.width)x\(mockup.rect.height) | — | FAIL |")
        failures += 1
        return
    }
    let dims = "\(capture.width)x\(capture.height)"
    let mockupDims = "\(mockup.rect.width)x\(mockup.rect.height)"
    guard capture.width == mockupImage.width, capture.height == mockupImage.height else {
        lines.append("| \(label) | \(theme) | \(mockup.selector) | \(dims) | \(mockupDims) | — | FAIL |")
        failures += 1
        return
    }
    let delta = meanDifference(capture, mockupImage)
    let verdict = reviewOnly ? "REVIEW (state differs in mockup)" : (delta <= tolerance ? "PASS" : "FAIL")
    if verdict == "FAIL" { failures += 1 }
    lines.append("| \(label) | \(theme) | \(mockup.selector) | \(dims) | \(mockupDims) | \(String(format: "%.1f", delta)) | \(verdict) |")
}

for route in routes {
    for theme in themes {
        let captureURL = capturesDir.appendingPathComponent("\(route)-\(theme).png")
        switch route {
        case "03-permissions-onboarding":
            if let first = measurement(route: route, theme: theme, selector: ".onboarding-card", index: 0) {
                compare("03 card", route: route, theme: theme, captureURL: captureURL,
                        captureCrop: CGRect(x: 0, y: 0, width: 430, height: 367), mockup: first)
            }
            if let second = measurement(route: route, theme: theme, selector: ".onboarding-card", index: 1) {
                compare("03 guide", route: route, theme: theme, captureURL: captureURL,
                        captureCrop: CGRect(x: 454, y: 0, width: 430, height: 366), mockup: second)
            }
        case "07-operation-preview":
            if let primary = measurement(route: route, theme: theme, selector: ".preview", index: 0) {
                compare("07 primary", route: route, theme: theme, captureURL: captureURL,
                        captureCrop: CGRect(x: 0, y: 0, width: 320, height: 278), mockup: primary, reviewOnly: true)
            }
        default:
            if let item = measurement(route: route, theme: theme) {
                compare(route, route: route, theme: theme, captureURL: captureURL,
                        captureCrop: nil, mockup: item)
            }
        }
    }
}

lines.append("")
lines.append(failures == 0 ? "**Result: PASS**" : "**Result: FAIL (\(failures) surf\(failures == 1 ? "ace" : "aces"))**")
let report = lines.joined(separator: "\n") + "\n"
try report.write(to: reportURL, atomically: true, encoding: .utf8)
print(report)
exit(failures == 0 ? 0 : 1)
