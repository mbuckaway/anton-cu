//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct OnboardingFlowReviewTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.onboardingflow.\(UUID().uuidString)") ?? .standard
    }

    private func guideJSON(variant: String, pane: String) -> String {
        """
        {"ok":true,"variant":"\(variant)","pane":"\(pane)",
         "permissions":{"accessibility":true,"screen_recording":false}}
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

    @Test("start retries auto-open after a transient disconnected reply")
    func autoOpenRetriesAfterTransientFailure() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [
                .error("disconnected"),
                .ok(ensureJSON(accessibility: true, screen: false)),
            ],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(client: environment.client(), defaults: makeDefaults())

        await presenter.start()

        #expect(presenter.isOnboardingVisible)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 2)
    }

    @Test("auto-open runs once per install only when a required permission is missing")
    func autoOpenOnceWhenPermissionMissing() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let presenter = PanelPresenter(client: environment.client(), defaults: defaults)

        await presenter.start()

        #expect(presenter.isOnboardingVisible)
        #expect(presenter.rememberedDestination == .dashboard)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)

        await presenter.handleOnboardingAction("close-onboarding")
        #expect(!presenter.isOnboardingVisible)
        #expect(defaults.bool(forKey: OnboardingModel.completedKey))

        let secondEnvironment = try TestEnvironment()
        defer { secondEnvironment.cleanup() }
        let secondServer = try makeServer(secondEnvironment, admin: [
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { secondServer.stop() }
        let second = PanelPresenter(client: secondEnvironment.client(), defaults: defaults)
        await second.start()
        #expect(!second.isOnboardingVisible)
        #expect(secondServer.adminRequestCount(op: "permissions.ensure") == 0)
    }

    @Test("auto-open does not fire when permissions are granted or unavailable", arguments: [true, false])
    func autoOpenNotWhenGrantedOrUnavailable(granted: Bool) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server: FakeRuntimeServer
        if granted {
            server = try makeServer(environment, admin: [
                "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: true))],
            ])
        } else {
            server = try makeServer(environment, admin: [
                "permissions.ensure": [.notImplemented("permissions.ensure")],
            ])
        }
        defer { server.stop() }
        let presenter = PanelPresenter(client: environment.client(), defaults: makeDefaults())

        await presenter.start()

        #expect(!presenter.isOnboardingVisible)
    }

    @Test("manual grant-permissions still opens the card after onboarding completed")
    func manualGrantStillOpens() async {
        let defaults = makeDefaults()
        defaults.set(true, forKey: OnboardingModel.completedKey)
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration), defaults: defaults)
        presenter.show(.dashboard)
        presenter.push(.computerApps)

        await presenter.raiseOnboarding(from: .computerApps)

        #expect(presenter.isOnboardingVisible)
        await presenter.handleOnboardingAction("close-onboarding")
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("close-onboarding dismisses the presenter, restores origin and leaves permission values unchanged")
    func closeRestoresOrigin() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let presenter = PanelPresenter(client: environment.client(), defaults: defaults)
        presenter.show(.dashboard)
        presenter.push(.computerApps)
        await presenter.raiseOnboarding(from: .computerApps)
        let before = presenter.onboarding.permissions

        await presenter.handleOnboardingAction("close-onboarding")

        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .computerApps)
        #expect(presenter.onboarding.permissions == before)
        #expect(defaults.bool(forKey: OnboardingModel.completedKey))
    }

    @Test("applying onboarding dismisses the card and returns to the origin route")
    func appliedReturnsToOrigin() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let presenter = PanelPresenter(client: environment.client(), defaults: defaults)
        presenter.show(.dashboard)
        presenter.push(.computerApps)
        await presenter.raiseOnboarding(from: .computerApps)

        await presenter.handleOnboardingAction("permissions-turned-on")
        await presenter.handleOnboardingAction("permissions-finish")

        #expect(presenter.onboarding.step == .applied)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .computerApps)
        #expect(defaults.bool(forKey: OnboardingModel.completedKey))
    }

    @Test("the guide callback opens the service-returned pane token and renders it", arguments: [
        ("legacy_accessibility", "accessibility", GuidePane.accessibility),
        ("system_app_protection_override", "system_app_protection_override", .systemAppProtectionOverride),
        ("system_app_protection_override", "privacy_and_security_root", .privacyAndSecurityRoot),
    ])
    func guideCallbackOpensPane(variant: String, pane: String, expected: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: variant, pane: pane))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )
        await presenter.raiseOnboarding(from: .dashboard)

        let guide = try #require(presenter.onboarding.controls.first { $0.testID == "onboarding-guide" })
        #expect(guide.valueText == pane)
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        #expect(opened == [expected])
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isGuideVisible)
        let expectedVariant: GuideVariant = variant == "legacy_accessibility"
            ? .legacyAccessibility : .systemAppProtectionOverride
        #expect(presenter.guide.variant == expectedVariant)
        let forbidden = "By" + "pass"
        let keys = try CatalogFixture.allKeys().filter { $0.hasPrefix("onboarding.") }
        for key in keys {
            #expect(try !(CatalogFixture.value(for: key) ?? "").localizedCaseInsensitiveContains(forbidden))
        }
    }
}
