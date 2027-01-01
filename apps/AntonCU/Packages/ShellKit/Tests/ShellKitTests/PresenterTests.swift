//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import Foundation
@testable import ShellKit
import Testing

@MainActor
// swiftlint:disable:next type_body_length
struct PresenterTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.tests.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
    }

    private func makePresenter() -> PanelPresenter {
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/antoncu-missing.sock",
            tokenPath: "/tmp/antoncu-missing.token"
        )
        return PanelPresenter(client: UDSClient(configuration: configuration), defaults: makeDefaults())
    }

    @Test("ui10_presenter_and_status_item")
    func ui10_presenter_and_status_item() async {
        let presenter = makePresenter()

        #expect(presenter.statusItemCount == 1)
        #expect(presenter.hasDropdownMenu == false)
        #expect(presenter.isPanelVisible == false)

        presenter.statusItemClicked()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)

        presenter.statusItemClicked()
        #expect(!presenter.isPanelVisible)

        presenter.show(.dashboard)
        presenter.push(.computerApps)
        presenter.push(.settingsUpdates)
        #expect(presenter.currentRoute == .settingsUpdates)
        #expect(presenter.pop() == .computerApps)
        #expect(presenter.pop() == .dashboard)

        presenter.push(.computerApps)
        await presenter.raiseOnboarding(from: .computerApps)
        #expect(presenter.isOnboardingVisible)
        #expect(presenter.rememberedDestination == .computerApps)
        #expect(presenter.dismissOnboarding() == .computerApps)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("toggles the panel from the status item with no dropdown")
    func togglePanelWithNoDropdown() {
        let presenter = makePresenter()

        presenter.toggle()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)
        presenter.toggle()
        #expect(!presenter.isPanelVisible)
        #expect(presenter.hasDropdownMenu == false)
        let appSources = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
        let containsMenu = appSources.contains { file in
            ((try? String(contentsOf: file, encoding: .utf8)) ?? "").contains("NSMenu")
        }
        #expect(!containsMenu)
    }

    @Test("caps reconnect backoff and connection attempts")
    func reconnectUsesBoundedBackoff() {
        let configuration = UDSClientConfiguration(
            socketPath: "socket",
            tokenPath: "token",
            maxConnectAttempts: 3,
            baseRetryDelay: .milliseconds(150),
            maxRetryDelay: .seconds(2)
        )

        #expect(configuration.retryDelay(afterAttempt: 1) == .milliseconds(150))
        #expect(configuration.retryDelay(afterAttempt: 4) == .milliseconds(1200))
        #expect(configuration.retryDelay(afterAttempt: 5) == .seconds(2))
        #expect(configuration.retryDelay(afterAttempt: 50) == .seconds(2))
        #expect(configuration.maxConnectAttempts == 3)
    }

    @Test("keeps the shell free of service-state writes")
    func noServiceStateWrite() throws {
        // `WindowCapture.swift` writes only the verification PNG path supplied by the
        // `ANTON_CU_CAPTURE_WINDOW` env hook; it never writes service state.
        let verificationOnly = Set(["WindowCapture.swift"])
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        let writeTokens = [".write(to:", "createFile(", "createDirectory(", "removeItem("]
        var hits: [String] = []
        for file in files where !verificationOnly.contains(file.lastPathComponent) {
            let text = try String(contentsOf: file, encoding: .utf8)
            for token in writeTokens where text.contains(token) {
                hits.append("\(file.lastPathComponent):\(token)")
            }
        }
        #expect(hits.isEmpty)
    }

    @Test("keeps chrome identifiers host-owned and never adds the theme toggle")
    func chromeIdsAreHostOwned() throws {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        var hits: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            if text.contains("chrome.toggle-theme") {
                hits.append(file.lastPathComponent)
            }
        }
        #expect(hits.isEmpty)
        #expect(try !(RepoPaths.text(at: "apps/AntonCU/Sources/AntonCU/App.swift")).contains("NSMenu"))
    }

    @Test("anchors the panel top edge at the visible frame and clamps horizontally")
    func panelGeometryAnchorsAndClamps() {
        let visible = CGRect(x: 0, y: 0, width: 1440, height: 900)
        let frame = PanelGeometry.frame(route: .dashboard, statusItemTrailingEdge: 1300, visibleFrame: visible)

        let expectedX: CGFloat = 880
        #expect(frame.size == CGSize(width: 420, height: 736))
        #expect(frame.maxY == visible.maxY)
        #expect(frame.minX == expectedX)
        #expect(frame.minX <= visible.maxX - 8)

        let clamped = PanelGeometry.frame(route: .settingsUpdates, statusItemTrailingEdge: 2500, visibleFrame: visible)
        #expect(clamped.minX == visible.maxX - 8)
        let narrow = PanelGeometry.frame(route: .computerApps, statusItemTrailingEdge: 100, visibleFrame: visible)
        #expect(narrow.minX == visible.minX + 8)
        let short = PanelGeometry.frame(
            route: .securityLocalOnly,
            statusItemTrailingEdge: 1300,
            visibleFrame: CGRect(x: 0, y: 0, width: 1440, height: 500)
        )
        let expectedShortHeight: CGFloat = 484
        #expect(short.height == expectedShortHeight)
        #expect(short.maxY == 500)
    }

    @Test("uses the frozen non-activating panel style")
    func panelStyleIsNonActivating() {
        #expect(PanelWindowStyle.styleMask.contains(.nonactivatingPanel))
        #expect(PanelWindowStyle.styleMask.contains(.borderless))
        #expect(PanelWindowStyle.isFloatingPanel)
        #expect(PanelWindowStyle.collectionBehavior.contains(.moveToActiveSpace))
        #expect(PanelWindowStyle.collectionBehavior.contains(.fullScreenAuxiliary))
        #expect(!PanelWindowStyle.collectionBehavior.contains(.canJoinAllSpaces))
        #expect(!PanelWindowStyle.hidesOnDeactivate)
        #expect(!PanelWindowStyle.isReleasedWhenClosed)
    }

    @Test("opens the modern pane URL without a fallback when System Settings accepts it")
    func openPaneUsesModernURLWhenItSucceeds() {
        var opened: [URL] = []

        let result = HostActions.openPane(.screenRecording) { url in
            opened.append(url)
            return true
        }

        #expect(result)
        #expect(opened.map(\.absoluteString) == [
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture",
        ])
    }

    @Test("opens the legacy Settings URL only after the modern URL fails to open")
    func openPaneFallsBackToLegacyURL() {
        var opened: [URL] = []

        let result = HostActions.openPane(.accessibility) { url in
            opened.append(url)
            return opened.count > 1
        }

        #expect(result)
        #expect(opened.map(\.absoluteString) == [
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility",
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        ])
    }

    @Test("does not retry a pane that has no legacy fallback URL")
    func openPaneWithoutLegacyFallbackReportsFailure() {
        var opened: [URL] = []

        let result = HostActions.openPane(.privacyAndSecurityRoot) { url in
            opened.append(url)
            return false
        }

        #expect(result == false)
        #expect(opened.map(\.absoluteString) == [
            "x-apple.systempreferences:com.apple.preference.security",
        ])
    }

    @Test("relaunch defaults to opening a new instance before terminating")
    @MainActor
    func relaunchDefaultsOpenNewInstance() async {
        let appURL = URL(fileURLWithPath: "/Applications/AntonCU.app")
        let result = await HostActions.openNewInstance(appURL) { _, _, completion in
            completion(nil, nil)
        }
        var createsNewInstance = false
        let opened = await HostActions.openNewInstance(appURL) { _, configuration, completion in
            createsNewInstance = configuration.createsNewApplicationInstance
            completion(NSRunningApplication.current, nil)
        }

        #expect(result == false)
        #expect(opened == true)
        #expect(createsNewInstance)
    }

    @Test("opening a missing app bundle reports failure through the workspace")
    @MainActor
    func openNewInstanceMissingBundleFails() async {
        let opened = await HostActions.openNewInstance(URL(fileURLWithPath: "/nonexistent/AntonCU.app"))

        #expect(!opened)
    }

    @Test("reads the Safari launch date safely")
    @MainActor
    func safariLaunchDateSafe() {
        let date = HostActions.safariLaunchDate()

        if let date {
            #expect(date.timeIntervalSinceNow <= 0)
        } else {
            #expect(date == nil)
        }
    }

    @Test("relaunch opens a new bundle instance and then terminates the current app")
    func relaunchOpensNewInstanceThenTerminates() async {
        let bundle = URL(fileURLWithPath: "/Applications/AntonCU.app", isDirectory: true)
        var opened: [URL] = []
        var terminated = 0

        await HostActions.relaunch(
            bundleURL: bundle,
            open: { url in
                opened.append(url)
                return true
            },
            terminate: { terminated += 1 }
        )

        #expect(opened == [bundle])
        #expect(terminated == 1)
    }

    @Test("relaunch keeps the current app running when the new instance fails to open")
    func relaunchSkipsTerminateWhenOpenFails() async {
        let bundle = URL(fileURLWithPath: "/Applications/AntonCU.app", isDirectory: true)
        var terminated = 0

        await HostActions.relaunch(
            bundleURL: bundle,
            open: { _ in false },
            terminate: { terminated += 1 }
        )

        #expect(terminated == 0)
    }

    @Test("terminate runs the host termination action")
    func terminateInvokesInjectedAction() {
        var terminated = 0

        HostActions.terminate { terminated += 1 }

        #expect(terminated == 1)
    }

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

    private func makeServer(
        _ environment: TestEnvironment, admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @Test("grant-permissions hides the main panel, opens the first unmet pane and shows the guide panel")
    func grantPermissionsShowsGuidePanel() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        presenter.push(.computerApps)

        await presenter.beginPermissionGuide(from: .computerApps)

        #expect(!presenter.isPanelVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isGuideVisible)
        #expect(presenter.guide.isVisible)
        #expect(presenter.guide.isUserStarted)
        #expect(presenter.guide.phase == .accessibility)
        #expect(presenter.rememberedDestination == .computerApps)
        #expect(opened == [.accessibility])
    }

    @Test("grant-permissions does nothing when both required permissions are already granted")
    func grantPermissionsNoOpWhenGranted() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        presenter.push(.computerApps)

        await presenter.beginPermissionGuide(from: .computerApps)

        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .computerApps)
        #expect(!presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)
        #expect(opened.isEmpty)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        #expect(server.adminRequestCount(op: "permissions.guide") == 0)
        let request = try #require(server.adminRequest(op: "permissions.ensure"))
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["needs_ax"] as? Bool == false)
        #expect(args["needs_screen"] as? Bool == false)
        #expect(args.count == 2)
    }
}
