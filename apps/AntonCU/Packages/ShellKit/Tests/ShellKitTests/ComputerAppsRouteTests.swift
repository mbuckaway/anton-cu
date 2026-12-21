//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct ComputerAppsRouteTests {
    static func statusJSON(enabled: Bool, accessibility: Bool = true, screen: Bool = false) -> String {
        """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":\(accessibility),"screen_recording":\(screen),
           "input_monitoring":"not_required","full_disk_access":"needs_action"},
         "desktop_access":{"state":"available","enabled":\(enabled)},
         "agents":{"state":"available","detected":[]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
    }

    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.computerapps.\(UUID().uuidString)"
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

    @Test("ui02_computer_apps")
    func ui02_computer_apps() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: ["status.get": [.ok(Self.statusJSON(enabled: true))]])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())

        await model.panelDidOpen()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "02-computer-apps" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 11)
        #expect(model.warningKey == "computer-apps.warning.desktop-access")
        let warning = try #require(try CatalogFixture.value(for: "computer-apps.warning.desktop-access"))
        #expect(warning.contains("blocks new computer requests"))
        #expect(warning.contains("finishes safely"))
        #expect(model.permissions.accessibility == .granted)
        #expect(model.permissions.screenRecording == .missing)
        #expect(model.permissions.inputMonitoring == .notRequired)
        #expect(model.permissions.fullDiskAccess == .needsAction)
        #expect(model.desktopAccess == .on)
        let toggle = try #require(model.controls.first { $0.testID == "toggle-desktop-access" })
        #expect(toggle.isOn == true)
    }

    @Test("ui12_desktop_access_toggle")
    func ui12_desktop_access_toggle() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(Self.statusJSON(enabled: true)), .ok(Self.statusJSON(enabled: false))],
            "desktop_access.set": [.ok(#"{"ok":true,"enabled":false}"#)],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())
        await model.panelDidOpen()

        await model.toggleDesktopAccess()

        let request = try #require(server.adminRequest(op: "desktop_access.set"))
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["enabled"] as? Bool == false)
        #expect(server.adminRequestCount(op: "status.get") == 2)
        #expect(model.desktopAccess == .off)
        #expect(model.controls.first { $0.testID == "toggle-desktop-access" }?.isOn == false)
    }

    @Test("desktop_access.set write error is typed and the toggle reverts to service truth")
    func desktopAccessWriteErrorReverts() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(Self.statusJSON(enabled: true))],
            "desktop_access.set": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())
        await model.panelDidOpen()

        await model.toggleDesktopAccess()

        #expect(model.writeError == .invalidRequest)
        #expect(model.writeError?.copyKey == "error.invalid_request")
        #expect(model.texts.map(\.copyKey).contains("error.invalid_request"))
        #expect(try CatalogFixture.value(for: "error.invalid_request") != nil)
        #expect(model.desktopAccess == .on)
        #expect(model.controls.first { $0.testID == "toggle-desktop-access" }?.isOn == true)
        #expect(server.adminRequestCount(op: "status.get") == 1)
    }

    @Test("renders permission values from the service and never decides a permission")
    func permissionRowsComeFromService() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(Self.statusJSON(enabled: false, accessibility: false, screen: true))],
        ])
        defer { server.stop() }
        let model = ComputerAppsModel(client: environment.client())

        await model.panelDidOpen()

        #expect(model.permissions.accessibility == .missing)
        #expect(model.permissions.screenRecording == .granted)
        #expect(model.desktopAccess == .off)
        let accessibility = try #require(model.controls.first { $0.testID == "permission-accessibility" })
        #expect(accessibility.valueKey == "state.permission.missing")
    }

    @Test("renders a typed unavailable state when disconnected")
    func disconnectedRendersUnavailable() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = ComputerAppsModel(client: environment.client(maxAttempts: 1))

        await model.panelDidOpen()

        #expect(model.statusError == .disconnected)
        #expect(model.controls.count == 11)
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
        #expect(pane.systemSettingsURL?.absoluteString == expected)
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
        #expect(model.statusError == nil)
    }

    @Test("accessibilityGuidePane reports an invalid guide reply without a pane", arguments: [
        #"{"ok":true,"variant":"legacy_accessibility"}"#,
        #"{"ok":true,"variant":"legacy_accessibility","pane":"not_a_pane"}"#,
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
        #expect(model.statusError == .unexpected(code: "invalid_guide"))
    }

    @Test("accessibilityGuidePane surfaces a service error as a typed status error")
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
        #expect(model.statusError == .invalidRequest)
    }
}
