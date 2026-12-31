//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

private enum OnboardingRouteFixtures {
    static let guideControlIDs = [
        "guide-close", "guide-step-accessibility", "guide-step-screen-recording", "guide-step-done",
        "guide-hint", "guide-app-drag", "guide-app-choose", "guide-status", "permissions-apply",
    ]
}

@MainActor
@Suite(.serialized) struct OnboardingRouteTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.onboarding.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
    }

    private func guideJSON(variant: String, pane: String, accessibility: Bool = true, screen: Bool = false) -> String {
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

    private func makeServer(
        _ environment: TestEnvironment,
        admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    private func routeControls(
        onboarding: OnboardingModel, guide: PermissionGuideModel
    ) -> [ControlSpec] {
        onboarding.controls + guide.controls
    }

    @Test("ui03_permissions_onboarding")
    func ui03_permissions_onboarding() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [
                .ok(ensureJSON(accessibility: true, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: true)),
            ],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        await model.panelDidOpen()
        let guide = PermissionGuideModel(client: environment.client())
        let controls = routeControls(onboarding: model, guide: guide)
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "03-permissions-onboarding" })
        #expect(controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(controls.map(\.role) == screen.controls.map(\.role))
        #expect(controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(controls.count == 18)
        #expect(Array(controls.map(\.testID).suffix(9)) == OnboardingRouteFixtures.guideControlIDs)
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        let guideArgs = try #require(server.adminRequest(op: "permissions.guide")?["args"] as? [String: Any])
        #expect(guideArgs["kind"] as? String == "accessibility")
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        #expect(model.step == .idle)
        #expect(model.guideVariant == .legacyAccessibility)
        #expect(model.guidePane == .accessibility)
        #expect(model.variantIndex == 0)

        await model.handle("permissions-turned-on")
        #expect(model.step == .checked)
        #expect(model.controls.first { $0.testID == "permissions-finish" }?.isEnabled == true)

        await model.handle("permissions-finish")
        #expect(model.step == .applied)
        #expect(model.isCompleted)
        #expect(model.missingPermissionKeys.isEmpty)
    }

    @Test("renders the OS-aware guide variant and pane returned by permissions.guide", arguments: [
        ("legacy_accessibility", "accessibility", 0, GuidePane.accessibility),
        ("system_app_protection_override", "system_app_protection_override", 1, GuidePane.systemAppProtectionOverride),
        ("system_app_protection_override", "privacy_and_security_root", 1, GuidePane.privacyAndSecurityRoot),
    ])
    func guideVariantRendering(variant: String, pane: String, index: Int, expectedPane: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: variant, pane: pane))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        await model.panelDidOpen()

        #expect(model.guideVariant?.rawValue == variant)
        #expect(model.guidePane == expectedPane)
        #expect(model.variantIndex == index)
        #expect(model.guidePaneToken == pane)
        #expect(model.controls.first { $0.testID == "onboarding-guide" }?.valueText == pane)
        #expect(model.guideCopyKey == "onboarding.guide")
        #expect(model.guideHintKey == "onboarding.guide.hint")
        #expect(model.guideDragKey == "onboarding.guide.drag")
        #expect(model.settingsToggleKey == "onboarding.settings-toggle")
    }

    @Test("finish with a missing permission names it, stays open and does not complete")
    func finishWithMissingPermissionStaysOpen() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let model = OnboardingModel(client: environment.client(), defaults: defaults)
        await model.panelDidOpen()
        await model.handle("permissions-turned-on")

        await model.handle("permissions-finish")

        #expect(model.step == .checked)
        #expect(model.missingPermissionKeys == ["onboarding.screen-recording"])
        #expect(!defaults.bool(forKey: OnboardingModel.completedKey))
    }

    @Test("close-onboarding dismisses without changing permissions and writes the flag")
    func closeOnboardingWritesFlag() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let model = OnboardingModel(client: environment.client(), defaults: defaults)
        await model.panelDidOpen()
        let before = model.permissions

        await model.handle("close-onboarding")

        #expect(model.permissions == before)
        #expect(model.step == .idle)
        #expect(defaults.bool(forKey: OnboardingModel.completedKey))
    }

    @Test("auto-opens once per install via onboarding.completed")
    func autoOpensOncePerInstall() async throws {
        let defaults = makeDefaults()
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let first = OnboardingModel(client: environment.client(), defaults: defaults)
        #expect(first.shouldAutoOpen(permissionMissing: true))
        #expect(!first.shouldAutoOpen(permissionMissing: false))
        await first.panelDidOpen()
        await first.handle("close-onboarding")

        let second = OnboardingModel(client: environment.client(), defaults: defaults)
        #expect(!second.shouldAutoOpen(permissionMissing: true))
    }

    @Test("returns to the route that raised the onboarding card")
    func returnsToOriginRoute() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let configuration = UDSClientConfiguration(
            socketPath: environment.socketPath,
            tokenPath: environment.tokenPath,
            maxConnectAttempts: 1
        )
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration), defaults: makeDefaults())
        presenter.show(.dashboard)
        presenter.push(.computerApps)
        await presenter.raiseOnboarding(from: .computerApps)

        let returned = presenter.dismissOnboarding()

        #expect(returned == .computerApps)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("rejects a guide reply whose variant or pane is invalid", arguments: [
        #"{"ok":true,"variant":"bogus","pane":"accessibility"}"#,
        #"{"ok":true,"pane":"accessibility"}"#,
        #"{"ok":true,"variant":"legacy_accessibility","pane":"not_a_pane"}"#,
    ])
    func guideReplyRejectsInvalidVariantOrPane(reply: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(reply)],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        await model.panelDidOpen()

        #expect(model.guideState == .unavailable(.unexpected(code: "invalid_guide")))
        #expect(model.errorKeys == ["error.unexpected"])
        #expect(model.guidePane == nil)
        #expect(model.variantIndex == 0)
    }

    @Test("renders an honest unavailable state when permissions.guide is not implemented")
    func guideUnavailable() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["permissions.guide"] = [.notImplemented("permissions.guide")]
        configuration.adminReplies["permissions.ensure"] = [.notImplemented("permissions.ensure")]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        await model.panelDidOpen()

        let guide = PermissionGuideModel(client: environment.client())
        #expect(model.guideState == .unavailable(.unavailable(op: "permissions.guide")))
        #expect(model.guidePane == nil)
        #expect(routeControls(onboarding: model, guide: guide).count == 18)
    }

    @Test("never uses a timer or sleep loop and never instructs the Bypass path")
    func noTimerAndNoBypassCopy() throws {
        let onboardingFiles = RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Onboarding")
        #expect(!onboardingFiles.isEmpty)
        for file in onboardingFiles {
            let text = try String(contentsOf: file, encoding: .utf8)
            #expect(!text.contains("Timer"))
            #expect(!text.contains("sleep"))
        }
        let forbidden = "By" + "pass"
        let onboardingKeys = try CatalogFixture.allKeys().filter { $0.hasPrefix("onboarding.") }
        #expect(!onboardingKeys.isEmpty)
        for key in onboardingKeys {
            let value = try CatalogFixture.value(for: key) ?? ""
            #expect(!value.localizedCaseInsensitiveContains(forbidden))
        }
    }

    @Test("the card's settings toggle starts the guide panel and closing restores the route")
    func settingsToggleStartsGuidePanel() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        await presenter.raiseOnboarding(from: .dashboard)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")
        #expect(opened == [.accessibility])
        #expect(presenter.isGuideVisible)
        #expect(presenter.guide.phase == .accessibility)

        await presenter.handleGuideAction("guide-close")
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .dashboard)
        #expect(presenter.rememberedDestination == nil)
    }
}
