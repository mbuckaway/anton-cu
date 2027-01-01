//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import SwiftUI
import Testing

@MainActor
@Suite(.serialized) struct PermissionGuidePanelTests {
    private func guideJSON(
        variant: String, pane: String, accessibility: Bool, screen: Bool
    ) -> String {
        """
        {"ok":true,"variant":"\(variant)","pane":"\(pane)",
         "permissions":{"accessibility":\(accessibility),"screen_recording":\(screen),
           "input_monitoring":"not_required"}}
        """
    }

    private func ensureJSON(accessibility: Bool, screen: Bool) -> String {
        """
        {"ok":true,"accessibility":\(accessibility),"screen_recording":\(screen),
         "input_monitoring":"not_required"}
        """
    }

    private func makeModel(
        variant: GuideVariant, accessibility: Bool, screen: Bool
    ) -> PermissionGuideModel {
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/guide-panel-missing.sock", tokenPath: "/tmp/guide-panel-missing.token"
        )
        let model = PermissionGuideModel(client: UDSClient(configuration: configuration))
        model.begin(
            variant: variant,
            pane: variant == .legacyAccessibility ? .accessibility : .systemAppProtectionOverride,
            permissions: PermissionSnapshot(json: .object([
                "accessibility": .bool(accessibility),
                "screen_recording": .bool(screen),
            ]))
        )
        return model
    }

    @Test("the guide panel is a clear rounded non-activating floating panel with a shadow")
    func panelStyleMatchesGuideContract() {
        _ = NSApplication.shared
        let panel = GuidePanel(size: CGSize(width: 430, height: 320))
        let content = NSView(frame: NSRect(x: 0, y: 0, width: 430, height: 320))
        panel.contentView = content
        panel.applyRoundedMask()

        #expect(PermissionGuidePanelStyle.styleMask.contains(.nonactivatingPanel))
        #expect(PermissionGuidePanelStyle.styleMask.contains(.borderless))
        #expect(panel.canBecomeKey)
        #expect(!panel.canBecomeMain)
        #expect(panel.isFloatingPanel)
        #expect(panel.level == PermissionGuidePanelStyle.level)
        #expect(panel.collectionBehavior.contains(.moveToActiveSpace))
        #expect(panel.collectionBehavior.contains(.fullScreenAuxiliary))
        #expect(!panel.hidesOnDeactivate)
        #expect(!panel.isReleasedWhenClosed)
        #expect(!panel.isOpaque)
        #expect(panel.backgroundColor == .clear)
        #expect(panel.hasShadow)
        #expect(content.wantsLayer)
        #expect(content.layer?.cornerRadius == PermissionGuidePanelStyle.cornerRadius)
        #expect(content.layer?.masksToBounds == true)
    }

    @Test("a panel without a content view ignores the rounded-mask request")
    func panelWithoutContentViewIgnoresMask() {
        _ = NSApplication.shared
        let panel = GuidePanel(size: CGSize(width: 320, height: 200))
        panel.contentView = nil

        panel.applyRoundedMask()

        #expect(panel.contentView == nil)
    }

    @Test("renders the guide view for every phase and guide variant", arguments: [
        (GuideVariant.legacyAccessibility, false, false, 0),
        (.legacyAccessibility, true, false, 1),
        (.systemAppProtectionOverride, false, false, 0),
        (.systemAppProtectionOverride, true, false, 1),
        (.legacyAccessibility, true, true, 2),
        (.systemAppProtectionOverride, true, true, 2),
    ])
    func rendersGuideViewStates(
        variant: GuideVariant, accessibility: Bool, screen: Bool, phaseIndex: Int
    ) {
        _ = NSApplication.shared
        let model = makeModel(variant: variant, accessibility: accessibility, screen: screen)
        let hosting = NSHostingView(rootView: PermissionGuideView(model: model) { _ in })
        hosting.frame = NSRect(x: 0, y: 0, width: 430, height: 320)
        hosting.layoutSubtreeIfNeeded()

        let fitting = hosting.fittingSize
        let expectedPhase = phaseIndex == 0 ? "accessibility"
            : phaseIndex == 1 ? "screen_recording" : "done"
        #expect(model.phase.rawValue == expectedPhase)
        #expect(fitting.width >= Size.onboardingCardWidth)
        #expect(fitting.height > 0)
    }

    @Test("shows the panel when the guide becomes visible and hides it when closed")
    func controllerTracksGuideVisibility() async throws {
        _ = NSApplication.shared
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let defaults = UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.guidepanel.\(UUID().uuidString)")
            ?? .standard
        let presenter = PanelPresenter(
            client: environment.client(), defaults: defaults, openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        let controller = PermissionGuidePanelController(presenter: presenter)
        presenter.show(.dashboard)

        await presenter.beginPermissionGuide(from: .dashboard)
        #expect(presenter.isGuideVisible)
        #expect(controller.panel.isVisible)

        await presenter.handleGuideAction("guide-close")
        #expect(!presenter.isGuideVisible)
        #expect(!controller.panel.isVisible)
    }

    private func makeDockTracker(
        windows: @escaping () -> [[String: Any]],
        flipHeight: CGFloat = 700
    ) -> SettingsWindowTracker {
        // A 700-point-tall fake screen keeps the docked panel inside the visible frame of the
        // smallest headless runner display, so AppKit's window constraint never shifts it.
        let screen = SettingsScreenGeometry(
            frame: CGRect(x: 0, y: 0, width: 1440, height: 700),
            visibleFrame: CGRect(x: 0, y: 0, width: 1440, height: 700)
        )
        let dependencies = SettingsWindowTracker.Dependencies(
            windows: windows,
            bundleIdentifier: { _ in "com.apple.systempreferences" },
            screens: { [screen] },
            flipHeight: { flipHeight },
            runTask: { _ in nil }
        )
        return SettingsWindowTracker(dependencies: dependencies)
    }

    private func settingsWindow(at origin: CGPoint) -> [String: Any] {
        [
            kCGWindowOwnerPID as String: NSNumber(value: 42),
            kCGWindowLayer as String: NSNumber(value: 0),
            kCGWindowBounds as String: CGRect(
                x: origin.x, y: origin.y, width: 400, height: 300
            ).dictionaryRepresentation,
        ]
    }

    @Test("positions the guide panel beside System Settings before ordering it front")
    func panelStartsDockedBesideSettings() async throws {
        _ = NSApplication.shared
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try PermissionGuideTestSupport.makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let defaults = UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.dock.\(UUID().uuidString)")
            ?? .standard
        let presenter = PanelPresenter(
            client: environment.client(), defaults: defaults, openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        let tracker = makeDockTracker(windows: { [self.settingsWindow(at: CGPoint(x: 400, y: 100))] })
        let controller = PermissionGuidePanelController(presenter: presenter, tracker: tracker)
        presenter.show(.dashboard)

        await presenter.beginPermissionGuide(from: .dashboard)

        #expect(controller.panel.isVisible)
        #expect(controller.panel.frame.minX == 816)
        #expect(controller.panel.frame.maxY == 600)
        #expect(controller.panel.frame.width == Size.onboardingCardWidth)
        let source = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Permissions/PermissionGuidePanel.swift"
        )
        let setFrame = try #require(source.range(of: "panel.setFrame(frame, display: false)"))
        let orderFront = try #require(source.range(of: "panel.orderFrontRegardless()"))
        #expect(setFrame.lowerBound < orderFront.lowerBound)
    }

    @Test("relayouts the guide panel when the phase or display changes")
    func panelRelayoutsOnPhaseAndDisplayChange() async throws {
        _ = NSApplication.shared
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try PermissionGuideTestSupport.makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "system_app_protection_override", pane: "system_app_protection_override",
                accessibility: false, screen: false
            ))],
            "permissions.ensure": [
                .ok(ensureJSON(accessibility: false, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: false)),
            ],
        ])
        defer { server.stop() }
        let defaults = UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.relayout.\(UUID().uuidString)")
            ?? .standard
        let presenter = PanelPresenter(
            client: environment.client(), defaults: defaults, openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        var origin = CGPoint(x: 400, y: 100)
        let tracker = makeDockTracker(windows: { [self.settingsWindow(at: origin)] })
        let controller = PermissionGuidePanelController(presenter: presenter, tracker: tracker)
        presenter.show(.dashboard)
        await presenter.beginPermissionGuide(from: .dashboard)
        #expect(controller.panel.frame.maxY == 600)

        origin = CGPoint(x: 400, y: 200)
        await presenter.guide.refreshOnce()
        #expect(presenter.guide.phase == .screenRecording)
        #expect(controller.panel.frame.maxY == 500)

        origin = CGPoint(x: 400, y: 300)
        NotificationCenter.default.post(
            name: NSApplication.didChangeScreenParametersNotification, object: nil
        )
        for _ in 0 ..< 50 where controller.panel.frame.maxY != 400 {
            await Task.yield()
        }
        #expect(controller.panel.frame.maxY == 400)
    }
}
