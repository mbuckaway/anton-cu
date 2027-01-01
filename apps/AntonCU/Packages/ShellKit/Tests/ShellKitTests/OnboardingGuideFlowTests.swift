//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct OnboardingGuideFlowTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.guideflow.\(UUID().uuidString)") ?? .standard
    }

    private func guideJSON(
        variant: String, pane: String, accessibility: Bool = true, screen: Bool = false
    ) -> String {
        """
        {"ok":true,"variant":"\(variant)","pane":"\(pane)",
         "permissions":{"accessibility":\(accessibility),"screen_recording":\(screen)}}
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

    @Test("first-run auto-open shows the card and never opens a System Settings pane at launch")
    func firstRunAutoOpenDoesNotOpenPane() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.start()

        #expect(presenter.isOnboardingVisible)
        #expect(opened.isEmpty)
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
        #expect(presenter.onboarding.guideState == .unavailable(.unavailable(op: "permissions.guide")))
    }

    @Test("first-run auto-open loads the guide before showing the card")
    func startLoadsGuideBeforeShowingCard() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(client: environment.client(), defaults: makeDefaults())

        await presenter.start()

        #expect(presenter.isOnboardingVisible)
        #expect(presenter.onboarding.guidePane == .accessibility)
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
    }

    @Test("showing the onboarding card reloads the guide", arguments: [
        ("legacy_accessibility", "accessibility", GuidePane.accessibility),
        ("system_app_protection_override", "system_app_protection_override", .systemAppProtectionOverride),
    ])
    func showingCardReloadsGuide(variant: String, pane: String, expected: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [
                .ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility")),
                .ok(guideJSON(variant: variant, pane: pane)),
            ],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(client: environment.client(), defaults: makeDefaults())

        await presenter.raiseOnboarding(from: .dashboard)
        #expect(presenter.onboarding.guidePane == .accessibility)
        #expect(presenter.onboarding.errorKeys.isEmpty)
        await presenter.raiseOnboarding(from: .dashboard)

        #expect(presenter.onboarding.guidePane == expected)
        #expect(server.adminRequestCount(op: "permissions.guide") == 2)
    }

    @Test("beginPermissionGuide loads the guide and opens the first unmet pane", arguments: [
        ("legacy_accessibility", "accessibility", false, false, GuidePane.accessibility),
        (
            "system_app_protection_override", "system_app_protection_override", false, false,
            .systemAppProtectionOverride
        ),
        ("legacy_accessibility", "accessibility", true, false, GuidePane.screenRecording),
        ("system_app_protection_override", "system_app_protection_override", true, false, .screenRecording),
    ])
    func beginPermissionGuideOpensFirstUnmetPane(
        variant: String, pane: String, accessibility: Bool, screen: Bool, expected: GuidePane
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [
                .ok(guideJSON(variant: variant, pane: pane, accessibility: accessibility, screen: screen)),
            ],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )
        presenter.show(.dashboard)
        presenter.push(.computerApps)

        await presenter.beginPermissionGuide(from: .computerApps)

        #expect(opened == [expected])
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isGuideVisible)
        #expect(presenter.rememberedDestination == .computerApps)
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        let request = try #require(server.adminRequest(op: "permissions.guide"))
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["kind"] as? String == "accessibility")
    }

    @Test("beginPermissionGuide falls back to Accessibility when the guide service fails")
    func beginPermissionGuideFallsBackOnUnavailableGuide() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.notImplemented("permissions.guide")],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.beginPermissionGuide(from: .dashboard)

        #expect(opened == [.accessibility])
        #expect(!presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)
        #expect(presenter.guide.variant == nil)
        #expect(presenter.onboarding.guideState == .unavailable(.unavailable(op: "permissions.guide")))
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
    }

    @Test("settings toggle opens the Accessibility fallback when the guide fails", arguments: [
        (
            reply: FakeAdminReply.notImplemented("permissions.guide"),
            expectedError: AdminError.unavailable(op: "permissions.guide")
        ),
        (
            reply: FakeAdminReply.ok(#"{"ok":true,"variant":"bogus","pane":"accessibility"}"#),
            expectedError: AdminError.unexpected(code: "invalid_guide")
        ),
    ])
    func settingsToggleOpensFallbackPaneWhenGuideUnavailable(
        reply: FakeAdminReply, expectedError: AdminError
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [reply],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )
        await presenter.raiseOnboarding(from: .dashboard)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        #expect(opened == [.accessibility])
        #expect(presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)
        #expect(presenter.onboarding.guideState == .unavailable(expectedError))
        #expect(presenter.onboarding.lastError == expectedError)
        #expect(presenter.onboarding.errorKeys == [expectedError.copyKey])
        #expect(server.adminRequestCount(op: "permissions.guide") == 2)
    }

    @Test("settings toggle retries the guide and opens the recovered pane")
    func settingsToggleRetriesGuideWhenRecovered() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [
                .ok(#"{"ok":true,"variant":"bogus","pane":"accessibility"}"#),
                .ok(guideJSON(
                    variant: "system_app_protection_override",
                    pane: "system_app_protection_override",
                    accessibility: false,
                    screen: false
                )),
            ],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )
        await presenter.raiseOnboarding(from: .dashboard)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        #expect(opened == [.systemAppProtectionOverride])
        #expect(presenter.onboarding.guidePane == .systemAppProtectionOverride)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isGuideVisible)
        #expect(presenter.guide.variant == .systemAppProtectionOverride)
        #expect(server.adminRequestCount(op: "permissions.guide") == 2)
    }
}
