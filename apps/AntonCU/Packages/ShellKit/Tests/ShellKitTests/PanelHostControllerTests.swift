//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct PanelHostControllerTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.panelhost.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
    }

    private func makePresenter(
        openPane: @escaping (GuidePane) -> Void = { _ in }
    ) -> PanelPresenter {
        let defaults = makeDefaults()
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
    func hostOpensOnboardingAndGuide() async throws {
        _ = NSApplication.shared
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = [
            "permissions.guide": [.ok("""
            {"ok":true,"variant":"legacy_accessibility","pane":"accessibility",
             "permissions":{"accessibility":false,"screen_recording":false}}
            """)],
            "permissions.ensure": [.ok("""
            {"ok":true,"accessibility":false,"screen_recording":false,
             "input_monitoring":"not_required"}
            """)],
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        let statusItem = makeStatusItem()
        defer { NSStatusBar.system.removeStatusItem(statusItem) }
        let controller = PanelHostController(presenter: presenter, statusItem: statusItem)

        await controller.openOnboarding()
        #expect(presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)

        await controller.openPermissionGuide()
        #expect(presenter.isGuideVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.guide.isUserStarted)
        presenter.closePermissionGuide()
    }

    @Test("opening the onboarding card triggers exactly one panelDidOpen")
    func onboardingOpensWithSinglePanelDidOpen() async throws {
        _ = NSApplication.shared
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = [
            "permissions.guide": [.ok("""
            {"ok":true,"variant":"legacy_accessibility","pane":"accessibility",
             "permissions":{"accessibility":false,"screen_recording":false}}
            """)],
            "permissions.ensure": [.ok("""
            {"ok":true,"accessibility":false,"screen_recording":false,
             "input_monitoring":"not_required"}
            """)],
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        let controller = OnboardingWindowController(presenter: presenter)

        await presenter.raiseOnboarding(from: .dashboard)
        for _ in 0 ..< 200 where server.adminRequestCount(op: "permissions.ensure") == 0 {
            await Task.yield()
        }

        #expect(controller.panel.isVisible)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        #expect(server.adminRequestCount(op: "permissions.guide") == 2)
        _ = presenter.dismissOnboarding()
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
