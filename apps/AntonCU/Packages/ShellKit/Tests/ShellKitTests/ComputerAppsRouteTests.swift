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
}
