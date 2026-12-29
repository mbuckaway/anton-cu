//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import SwiftUI
import Testing

@MainActor
struct VisualCaptureTests {
    @Test("renders the route views and optionally writes captures for visual conformance")
    func captureRoutes() throws {
        let directory = ProcessInfo.processInfo.environment["ANTON_CU_CAPTURE_DIR"]
        let root: URL?
        if let directory, !directory.isEmpty {
            root = URL(fileURLWithPath: directory, isDirectory: true)
            try FileManager.default.createDirectory(at: #require(root), withIntermediateDirectories: true)
        } else {
            root = nil
        }
        let bundlePath = ProcessInfo.processInfo.environment["ANTON_CU_CAPTURE_BUNDLE"]
        if let bundlePath, let bundle = Bundle(path: bundlePath) {
            LocalizedCopy.bundle = bundle
        }
        for route in Route.allCases {
            for theme in ["light", "dark"] {
                let size = captureSize(for: route)
                let background = ZStack {
                    Color(nsColor: .windowBackgroundColor)
                    RouteHost.view(for: route)
                }
                let hosting = NSHostingView(rootView: AnyView(background))
                hosting.frame = NSRect(origin: .zero, size: size)
                let window = NSWindow(
                    contentRect: NSRect(origin: .zero, size: size),
                    styleMask: [.borderless],
                    backing: .buffered,
                    defer: false
                )
                window.appearance = NSAppearance(named: theme == "dark" ? .darkAqua : .aqua)
                window.contentView = hosting
                window.setFrameOrigin(.zero)
                hosting.layoutSubtreeIfNeeded()
                guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else {
                    Issue.record("no bitmap for \(route.slug) \(theme)")
                    continue
                }
                hosting.cacheDisplay(in: hosting.bounds, to: rep)
                #expect(rep.pixelsWide > 0 && rep.pixelsHigh > 0)
                if let root {
                    guard let data = rep.representation(using: .png, properties: [:]) else { continue }
                    try data.write(to: root.appendingPathComponent("\(route.slug)-\(theme).png"))
                }
            }
        }
    }

    private func captureSize(for route: Route) -> CGSize {
        switch route {
        case .permissionsOnboarding:
            CGSize(width: Size.onboardingCardWidth * 2 + Space.xl, height: 367)
        case .operationPreview:
            CGSize(width: Route.operationPreview.width, height: 510)
        default:
            CGSize(width: route.width, height: route.height)
        }
    }
}
