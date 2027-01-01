//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
// swiftlint:disable:next type_body_length
@Suite(.serialized) struct PermissionGuideWiringTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.guidewiring.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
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

    @Test("grant-permissions opens Screen Recording when Accessibility is already granted")
    func grantPermissionsOpensScreenRecordingWhenAccessibilityGranted() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "system_app_protection_override", pane: "system_app_protection_override",
                accessibility: true, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)

        await presenter.beginPermissionGuide(from: .dashboard)

        #expect(opened == [.screenRecording])
        #expect(presenter.guide.phase == .screenRecording)
        #expect(presenter.guide.variant == .systemAppProtectionOverride)
    }

    @Test("closing the guide restores the remembered route and shows the main panel")
    func closingGuideRestoresRememberedRoute() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        presenter.push(.computerApps)
        await presenter.beginPermissionGuide(from: .computerApps)

        await presenter.handleGuideAction("guide-close")

        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("the card's Open Settings action also starts the guide panel")
    func cardToggleStartsGuidePanel() async throws {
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
        await presenter.raiseOnboarding(from: .computerApps)
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        #expect(opened == [.accessibility])
        #expect(presenter.isGuideVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.guide.isUserStarted)
        #expect(presenter.rememberedDestination == .computerApps)
    }

    @Test("Done closes the guide panel after the hold when both permissions are granted")
    func doneClosesGuidePanel() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: true, screen: true
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let sink = PresenterTaskSink()
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { body in sink.submit(body) }
        )
        presenter.show(.dashboard)
        presenter.push(.computerApps)
        await presenter.beginPermissionGuide(from: .computerApps)
        #expect(presenter.guide.phase == .done)
        #expect(sink.bodies.count == 2)

        await sink.run(at: 1)

        #expect(!presenter.isGuideVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("verification guide hook shows the guide when both permissions are granted")
    func verificationGuideShowsWhenGranted() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "system_app_protection_override", pane: "system_app_protection_override",
                accessibility: true, screen: true
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)

        await presenter.beginPermissionGuide(from: .dashboard)
        #expect(!presenter.isGuideVisible)
        #expect(opened.isEmpty)

        await presenter.showPermissionGuideForVerification(from: .dashboard)

        #expect(presenter.isGuideVisible)
        #expect(presenter.guide.variant == .systemAppProtectionOverride)
        #expect(opened.isEmpty)
    }

    @Test("permissions apply relaunches for the Screen Recording step")
    func permissionsApplyRelaunches() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: true, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        var relaunched = 0
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: { relaunched += 1 }, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        await presenter.beginPermissionGuide(from: .dashboard)

        await presenter.handleGuideAction("permissions-apply")

        #expect(relaunched == 1)
    }

    @Test("the guide transition opens the next pane through the presenter")
    func guideTransitionOpensNextPane() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        await presenter.beginPermissionGuide(from: .dashboard)
        #expect(opened == [.accessibility])

        await presenter.guide.refreshOnce()

        #expect(opened == [.accessibility, .screenRecording])
        #expect(presenter.guide.phase == .screenRecording)
        await presenter.handleGuideAction("unknown-action")
        #expect(presenter.isGuideVisible)
    }

    @Test("starting the guide again while visible keeps the panel visible")
    func repeatedGuideStartKeepsPanelVisible() async throws {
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
        await presenter.raiseOnboarding(from: .dashboard)

        await presenter.handleOnboardingAction("settings-accessibility-toggle")
        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        #expect(opened == [.accessibility, .accessibility])
        #expect(presenter.isGuideVisible)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.guide.phase == .accessibility)
    }

    @Test("first-run auto-open never shows the guide panel")
    func firstRunAutoOpenDoesNotShowGuidePanel() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: true, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )

        await presenter.start()

        #expect(presenter.isOnboardingVisible)
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)
    }

    @Test("closing the card while the guide is visible closes the guide too")
    func closingCardClosesGuide() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        await presenter.raiseOnboarding(from: .dashboard)
        await presenter.handleOnboardingAction("settings-accessibility-toggle")

        await presenter.handleOnboardingAction("close-onboarding")

        #expect(!presenter.isGuideVisible && !presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .dashboard)
    }

    @Test("a guide load failure never shows the legacy guide copy")
    func guideLoadFailureDoesNotFallBackToLegacyCopy() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
            "permissions.guide": [.notImplemented("permissions.guide")],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)

        await presenter.beginPermissionGuide(from: .dashboard)

        #expect(opened == [.accessibility])
        #expect(!presenter.isGuideVisible)
        #expect(!presenter.guide.isUserStarted)
        #expect(presenter.guide.variant == nil)
        #expect(presenter.onboarding.guideVariant == nil)
        #expect(presenter.onboarding.guideState == .unavailable(.unavailable(op: "permissions.guide")))
    }

    @Test("raising the onboarding card while the guide is visible closes the guide first")
    func raiseOnboardingClosesVisibleGuide() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(
                variant: "legacy_accessibility", pane: "accessibility", accessibility: false, screen: false
            ))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { _ in },
            relaunch: {}, guideSleep: { _ in }, guideRunTask: { _ in nil }
        )
        presenter.show(.dashboard)
        await presenter.beginPermissionGuide(from: .dashboard)
        #expect(presenter.isGuideVisible)

        await presenter.raiseOnboarding(from: .dashboard)

        #expect(!presenter.isGuideVisible)
        #expect(presenter.isOnboardingVisible)
    }
}

@MainActor
private final class PresenterTaskSink {
    private(set) var bodies: [@MainActor () async -> Void] = []

    func submit(_ body: @escaping @MainActor () async -> Void) -> Task<Void, Never>? {
        bodies.append(body)
        return nil
    }

    func run(at index: Int) async {
        guard bodies.indices.contains(index) else { return }
        await bodies[index]()
    }
}
