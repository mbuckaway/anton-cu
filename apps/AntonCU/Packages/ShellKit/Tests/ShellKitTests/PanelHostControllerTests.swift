//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct PanelHostControllerTests {
    private func makePresenter(
        openPane: @escaping (GuidePane) -> Void = { _ in }
    ) -> PanelPresenter {
        let suite = "io.github.mbuckaway.anton-cu.panelhost.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite) ?? .standard
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/antoncu-panelhost-missing.sock",
            tokenPath: "/tmp/antoncu-panelhost-missing.token"
        )
        return PanelPresenter(
            client: UDSClient(configuration: configuration), defaults: defaults, openPane: openPane,
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
    }

    private func makeStatusItem() -> NSStatusItem {
        NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    }

    @Test("the host controller drives the main panel window and lifecycle callbacks")
    func hostDrivesMainPanelWindow() {
        _ = NSApplication.shared
        let presenter = makePresenter()
        let statusItem = makeStatusItem()
        defer { NSStatusBar.system.removeStatusItem(statusItem) }
        let controller = PanelHostController(presenter: presenter, statusItem: statusItem)

        controller.toggle()
        #expect(presenter.isPanelVisible)
        #expect(controller.window.isVisible)
        controller.toggle()
        #expect(!presenter.isPanelVisible)

        controller.openDashboard()
        #expect(presenter.currentRoute == .dashboard)
        controller.open(routeSlug: Route.settingsUpdates.slug)
        #expect(presenter.currentRoute == .settingsUpdates)
        controller.open(routeSlug: "not-a-route")
        #expect(presenter.currentRoute == .settingsUpdates)

        controller.window.onSettings?()
        #expect(presenter.currentRoute == .settingsUpdates)
        presenter.hide()
        controller.window.onSettings?()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .settingsUpdates)
        controller.window.onDismiss?()
        #expect(!presenter.isPanelVisible)

        controller.toggle()
        controller.window.onCloseWindow?()
        #expect(!presenter.isPanelVisible)
        controller.toggle()
        controller.windowDidResignKey(Notification(name: NSWindow.didResignKeyNotification))
        #expect(!presenter.isPanelVisible)
    }

    @Test("the host controller opens the onboarding card and permission guide")
    func hostOpensOnboardingAndGuide() async {
        _ = NSApplication.shared
        let presenter = makePresenter()
        let statusItem = makeStatusItem()
        defer { NSStatusBar.system.removeStatusItem(statusItem) }
        let controller = PanelHostController(presenter: presenter, statusItem: statusItem)

        await controller.openOnboarding()
        #expect(presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)

        await controller.openPermissionGuide()
        #expect(presenter.isGuideVisible)
        #expect(presenter.guide.isUserStarted)
        presenter.closePermissionGuide()
    }

    @Test("the onboarding window controller shows and hides its panel")
    func onboardingWindowControllerVisibility() async {
        _ = NSApplication.shared
        let presenter = makePresenter()
        let controller = OnboardingWindowController(presenter: presenter)

        await presenter.raiseOnboarding(from: .dashboard)
        #expect(controller.panel.isVisible)
        _ = presenter.dismissOnboarding()
        #expect(!controller.panel.isVisible)
    }

    @Test("the onboarding window controller starts visible when the card is already raised")
    func onboardingWindowControllerStartsVisible() async {
        _ = NSApplication.shared
        let presenter = makePresenter()
        await presenter.raiseOnboarding(from: .dashboard)

        let controller = OnboardingWindowController(presenter: presenter)

        #expect(controller.panel.isVisible)
        _ = presenter.dismissOnboarding()
        #expect(!controller.panel.isVisible)
    }

    @Test("the preview window controller shows and hides its panel")
    func previewWindowControllerVisibility() {
        _ = NSApplication.shared
        let presenter = makePresenter()
        let controller = PreviewWindowController(presenter: presenter)

        controller.show()
        #expect(controller.panel.isVisible)
        controller.hide()
        #expect(!controller.panel.isVisible)
    }

    @Test("the shared floating panel keeps the non-activating style")
    func floatingPanelStyle() {
        _ = NSApplication.shared
        let panel = FloatingPanel(size: CGSize(width: 200, height: 100))

        #expect(panel.canBecomeKey)
        #expect(!panel.canBecomeMain)
        #expect(panel.isFloatingPanel)
        #expect(panel.level == .statusBar)
        #expect(!panel.isOpaque)
        #expect(panel.hasShadow)
    }
}
