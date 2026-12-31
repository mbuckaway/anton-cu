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
           "input_monitoring":"not_required","full_disk_access":"optional"}}
        """
    }

    private func ensureJSON(accessibility: Bool, screen: Bool) -> String {
        """
        {"ok":true,"accessibility":\(accessibility),"screen_recording":\(screen),
         "input_monitoring":"not_required","full_disk_access":"optional"}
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
}
