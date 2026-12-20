//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SecurityRouteTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false,
       "input_monitoring":"not_required","full_disk_access":"needs_action"}}
    """

    @Test("ui09_security_local_only")
    func ui09_security_local_only() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["status.get"] = [.ok(Self.statusJSON)]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let model = SecurityModel(client: environment.client())
        await model.panelDidOpen()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "09-security-local-only" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 13)
        #expect(model.controls.allSatisfy { $0.role == "group" || $0.role == "status" })
        #expect(model.controls.allSatisfy { $0.kind == "panel" || $0.kind == "status-row" })
        #expect(model.controls.allSatisfy { $0.isOn == nil })
        #expect(model.permissions.accessibility == .granted)
        #expect(model.permissions.screenRecording == .missing)
        #expect(model.permissions.inputMonitoring == .notRequired)
        #expect(model.permissions.fullDiskAccess == .needsAction)
        let accessibility = try #require(model.controls.first { $0.testID == "permission-accessibility" })
        #expect(accessibility.valueKey == "state.permission.granted")
        let posture = try #require(model.controls.first { $0.testID == "security-row-telemetry" })
        #expect(posture.valueKey == nil)
        #expect(server.adminRequestCount(op: "status.get") == 1)
        for op in ["desktop_access.set", "settings.set", "permissions.ensure", "mcp.safari.set"] {
            #expect(server.adminRequestCount(op: op) == 0)
        }
        let bridgeNote = try #require(try CatalogFixture.value(for: "security.bridge.not-built"))
        #expect(bridgeNote.contains("No browser bridge"))
        let telemetry = try #require(try CatalogFixture.value(for: "security.telemetry"))
        #expect(telemetry == "No telemetry")
    }

    @Test("renders disconnected errors and issues no request while hidden")
    func disconnectedAndHidden() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let offline = SecurityModel(client: environment.client(maxAttempts: 1))
        await offline.panelDidOpen()
        #expect(offline.statusError == .disconnected)
        #expect(offline.texts.map(\.copyKey).contains("error.disconnected"))

        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["status.get"] = [.ok(Self.statusJSON)]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let model = SecurityModel(client: environment.client())
        await model.panelDidOpen()
        #expect(server.adminRequestCount(op: "status.get") == 1)
        model.panelDidHide()
        await model.refresh()
        #expect(server.adminRequestCount(op: "status.get") == 1)
    }

    @Test("is reachable from open-security on settings and returns with Back")
    func reachableFromSettingsAndBack() {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration))
        presenter.show(.settingsUpdates)
        let settingsSecurity = SettingsModel(
            client: UDSClient(configuration: configuration),
            defaults: UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.security.\(UUID().uuidString)")
                ?? .standard,
            availableLocalizations: ["en"]
        )
        #expect(settingsSecurity.controls.map(\.testID).contains("open-security"))

        presenter.push(.securityLocalOnly)
        #expect(presenter.currentRoute == .securityLocalOnly)
        #expect(presenter.pop() == .settingsUpdates)
    }
}
