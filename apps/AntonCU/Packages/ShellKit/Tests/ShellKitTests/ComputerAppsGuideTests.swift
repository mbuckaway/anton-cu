//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct ComputerAppsGuideTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.computerapps.guide.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
    }

    private func guideJSON(variant: String, pane: String?) -> String {
        let paneField = pane.map { "\"pane\":\"\($0)\"," } ?? ""
        return """
        {"ok":true,"variant":"\(variant)",\(paneField)
         "permissions":{"accessibility":true,"screen_recording":true,
           "input_monitoring":"not_required","full_disk_access":"granted"}}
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

    @Test("open-accessibility-settings opens the pane returned by permissions.guide", arguments: [
        ("legacy_accessibility", "accessibility", GuidePane.accessibility),
        ("system_app_protection_override", "system_app_protection_override", .systemAppProtectionOverride),
        ("system_app_protection_override", "privacy_and_security_root", .privacyAndSecurityRoot),
    ])
    func accessibilitySettingsOpensServicePane(variant: String, pane: String, expected: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: variant, pane: pane))],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.handleComputerAppsAction("open-accessibility-settings")

        #expect(opened == [expected])
        let request = try #require(server.adminRequest(op: "permissions.guide"))
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["kind"] as? String == "accessibility")
        #expect(server.adminRequestCount(op: "permissions.guide") == 1)
    }

    @Test("screen-recording and full-disk-access buttons open their panes without a service call", arguments: [
        ("open-screen-recording-settings", GuidePane.screenRecording),
        ("open-full-disk-access-settings", .fullDiskAccess),
    ])
    func directPaneButtonsOpenWithoutServiceCall(testID: String, expected: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [:])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.handleComputerAppsAction(testID)

        #expect(opened == [expected])
        #expect(server.adminRequestCount(op: "permissions.guide") == 0)
        #expect(server.messages.isEmpty)
    }

    @Test("handleComputerAppsAction ignores controls it does not own", arguments: [
        "check-updates", "open-unknown-settings", "toggle-desktop-access",
    ])
    func unknownComputerAppsActionIsANoOp(testID: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [:])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.handleComputerAppsAction(testID)

        #expect(opened.isEmpty)
        #expect(server.messages.isEmpty)
    }

    @Test("maps each guide pane to its exact System Settings URL", arguments: [
        (GuidePane.accessibility, "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
        (.fullDiskAccess, "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"),
        (.screenRecording, "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"),
        (.systemAppProtectionOverride, "x-apple.systempreferences:com.apple.preference.security"),
        (.privacyAndSecurityRoot, "x-apple.systempreferences:com.apple.preference.security"),
    ])
    func guidePaneSettingsURL(pane: GuidePane, expected: String) {
        #expect(pane.systemSettingsURL.absoluteString == expected)
    }

    @Test("accessibilityGuidePane returns the service-returned pane", arguments: [
        ("legacy_accessibility", "accessibility", GuidePane.accessibility),
        ("system_app_protection_override", "system_app_protection_override", .systemAppProtectionOverride),
        ("system_app_protection_override", "privacy_and_security_root", .privacyAndSecurityRoot),
    ])
    func accessibilityGuidePaneParsesServicePane(variant: String, pane: String, expected: GuidePane) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: variant, pane: pane))],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())

        let resolved = await model.accessibilityGuidePane()

        #expect(resolved == expected)
        #expect(model.openError == nil)
        #expect(model.statusError == nil)
        #expect(model.errorKeys.isEmpty)
    }

    @Test("accessibilityGuidePane rejects an invalid guide reply without a pane", arguments: [
        #"{"ok":true,"variant":"legacy_accessibility"}"#,
        #"{"ok":true,"variant":"legacy_accessibility","pane":"not_a_pane"}"#,
        #"{"ok":true,"variant":"bogus","pane":"accessibility"}"#,
        #"{"ok":true,"pane":"accessibility"}"#,
    ])
    func accessibilityGuidePaneRejectsInvalidReply(reply: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(reply)],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())

        let resolved = await model.accessibilityGuidePane()

        #expect(resolved == nil)
        #expect(model.openError == .unexpected(code: "invalid_guide"))
        #expect(model.statusError == nil)
        #expect(model.errorKeys == ["error.unexpected"])
    }

    @Test("accessibilityGuidePane surfaces a service error as a separate guide error")
    func accessibilityGuidePaneSurfacesServiceError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())

        let resolved = await model.accessibilityGuidePane()

        #expect(resolved == nil)
        #expect(model.openError == .invalidRequest)
        #expect(model.statusError == nil)
        #expect(model.errorKeys == ["error.invalid_request"])
    }

    @Test("a permissions.guide success never clears a real status.get failure")
    func guideSuccessPreservesStatusError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.error("deadline_exceeded")],
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())
        await model.panelDidOpen()
        #expect(model.statusError == .deadlineExceeded)

        let resolved = await model.accessibilityGuidePane()

        #expect(resolved == .accessibility)
        #expect(model.openError == nil)
        #expect(model.statusError == .deadlineExceeded)
        #expect(model.errorKeys == ["error.deadline_exceeded"])
    }

    @Test("status and guide failures stay distinct in errorKeys")
    func statusAndGuideErrorsStayDistinct() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.error("deadline_exceeded")],
            "permissions.guide": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())
        await model.panelDidOpen()

        let resolved = await model.accessibilityGuidePane()

        #expect(resolved == nil)
        #expect(model.statusError == .deadlineExceeded)
        #expect(model.openError == .invalidRequest)
        #expect(model.errorKeys == ["error.deadline_exceeded", "error.invalid_request"])
    }

    @Test("open-accessibility-settings falls back to Privacy & Security root on an invalid guide", arguments: [
        #"{"ok":true,"variant":"legacy_accessibility"}"#,
        #"{"ok":true,"variant":"legacy_accessibility","pane":"not_a_pane"}"#,
        #"{"ok":true,"variant":"bogus","pane":"accessibility"}"#,
        #"{"ok":true,"pane":"accessibility"}"#,
    ])
    func accessibilitySettingsFallsBackOnInvalidGuide(reply: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(reply)],
        ])
        defer { server.stop() }
        var opened: [GuidePane] = []
        let presenter = PanelPresenter(
            client: environment.client(), defaults: makeDefaults(), openPane: { opened.append($0) }
        )

        await presenter.handleComputerAppsAction("open-accessibility-settings")

        #expect(opened == [.privacyAndSecurityRoot])
        #expect(presenter.computerApps.openError == .unexpected(code: "invalid_guide"))
        #expect(presenter.computerApps.statusError == nil)
    }

    @Test(
        "open-accessibility-settings falls back to Privacy & Security root when the guide service fails",
        arguments: [
            (
                reply: FakeAdminReply.notImplemented("permissions.guide"),
                expectedError: AdminError.unavailable(op: "permissions.guide")
            ),
            (reply: FakeAdminReply.error("invalid_request"), expectedError: AdminError.invalidRequest),
        ]
    )
    func accessibilitySettingsFallsBackOnServiceFailure(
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

        await presenter.handleComputerAppsAction("open-accessibility-settings")

        #expect(opened == [.privacyAndSecurityRoot])
        #expect(presenter.computerApps.openError == expectedError)
        #expect(presenter.computerApps.statusError == nil)
    }
}
