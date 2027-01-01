//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SettingsRouteTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.settings.\(UUID().uuidString)") ?? .standard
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

    private let settingsJSON = #"{"ok":true,"launch_at_login":true,"menu_bar_icon":"shield"}"#
    private let statusJSON = #"{"ok":true,"runtime_version":"0.7.10","status":"listening"}"#

    @Test("ui08_settings_updates")
    func ui08_settings_updates() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsJSON)],
            "status.get": [.ok(statusJSON)],
            "settings.set": [.ok(#"{"ok":true,"launch_at_login":false,"menu_bar_icon":"grid"}"#)],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let model = SettingsModel(client: environment.client(), defaults: defaults, availableLocalizations: ["en"])
        await model.panelDidOpen()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "08-settings-updates" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 10)
        #expect(model.launchAtLogin == true)
        #expect(model.runtimeVersion == "0.7.10")
        #expect(!model.controls.map(\.testID).contains("choose-menu-bar-icon"))
        #expect(model.showsLanguagePicker == false)
        #expect(model.controls.first { $0.testID == "choose-language" }?.isVisible == false)
        #expect(model.controls.map(\.copyKey).contains("settings.provenance"))
        #expect(model.controls.map(\.copyKey).contains("settings.privacy-telemetry"))
        #expect(model.texts.map(\.copyKey).contains("settings.about.build"))

        await model.handle("toggle-launch-at-login")
        #expect(server.adminRequestCount(op: "settings.set") == 1)
        let args = try #require(server.adminRequest(op: "settings.set")?["args"] as? [String: Any])
        #expect(args["launch_at_login"] as? Bool == false)
        #expect(model.launchAtLogin == false)

        let writes = server.adminRequestCount(op: "settings.set")
        #expect(writes == 1)
        #expect(server.adminRequestCount(op: "update.check") == 0)
        #expect(server.adminRequestCount(op: "update.prepare") == 0)
    }

    @Test("renders the six update states from injected state", arguments: UpdateBadgeState.allCases)
    func updateStates(state: UpdateBadgeState) throws {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let model = SettingsModel(
            client: UDSClient(configuration: configuration),
            defaults: makeDefaults(),
            availableLocalizations: ["en"],
            updateState: state
        )
        let badge = model.controls.first { $0.testID == "update-state" }
        let button = model.controls.first { $0.testID == "settings-check-updates" }

        #expect(badge?.valueKey == state.copyKey)
        #expect(badge?.a11yLabelKey == "settings.update-state.a11y")
        #expect(badge?.copyKey == "settings.update-state")
        #expect(badge?.a11y == "anton-cu.settings-updates.update-state")
        #expect(button?.isEnabled == state.isIdle)
        #expect(button?.valueVariant == state.labelVariant)
        let value = try #require(try CatalogFixture.value(for: state.copyKey))
        #expect(!value.isEmpty)
    }

    @Test("update-state badge carries the Update status accessibility label and state value")
    func updateBadgeA11yLabel() throws {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let model = SettingsModel(
            client: UDSClient(configuration: configuration),
            defaults: makeDefaults(),
            availableLocalizations: ["en"],
            updateState: .available
        )
        let badge = try #require(model.controls.first { $0.testID == "update-state" })
        let label = try #require(try CatalogFixture.value(for: "settings.update-state.a11y"))

        #expect(badge.a11yLabelKey == "settings.update-state.a11y")
        #expect(label == "Update status")
        #expect(badge.valueKey == "state.update.available")
        #expect(badge.a11y == "anton-cu.settings-updates.update-state")
        #expect(model.controls.count == 10)
    }

    @Test("the three-press button label variant follows the staged update")
    func stagedLabelVariant() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsJSON)],
            "status.get": [.ok(statusJSON)],
            "update.check": [.ok("""
            {"ok":true,"state":"available","version":"1.2.3",
             "asset_url":"https://example.invalid/AntonCU.dmg","sha256":"abc123",
             "signature_url":"https://example.invalid/AntonCU.sig"}
            """)],
            "update.prepare": [.ok(#"{"ok":true,"state":"available","staged":true}"#)],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        await model.handle("settings-check-updates")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 1)
        await model.handle("settings-check-updates")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 2)
        #expect(model.staged == true)
    }

    @Test("ignores the menu_bar_icon wire field and exposes no chooser control")
    func ignoresMenuBarIconWireField() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(#"{"ok":true,"launch_at_login":true,"menu_bar_icon":"sparkle"}"#)],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )

        await model.panelDidOpen()
        await model.handle("choose-menu-bar-icon")

        #expect(model.controls.count == 10)
        #expect(!model.controls.map(\.testID).contains("choose-menu-bar-icon"))
        #expect(!model.texts.map(\.copyKey).contains("settings.menu-bar-icon"))
        #expect(model.writeError == nil)
        #expect(server.adminRequestCount(op: "settings.set") == 0)
    }

    @Test("shows the language picker only with more than one localization and persists shell-locally")
    func languagePickerAndPersistence() {
        let defaults = makeDefaults()
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let english = SettingsModel(
            client: UDSClient(configuration: configuration),
            defaults: defaults,
            availableLocalizations: ["en"]
        )
        #expect(english.showsLanguagePicker == false)
        #expect(english.controls.first { $0.testID == "choose-language" }?.isVisible == false)

        let bilingual = SettingsModel(
            client: UDSClient(configuration: configuration),
            defaults: defaults,
            availableLocalizations: ["en", "fr"]
        )
        #expect(bilingual.showsLanguagePicker == true)
        #expect(bilingual.controls.first { $0.testID == "choose-language" }?.isVisible == true)
        bilingual.setLanguage("fr")
        #expect(bilingual.selectedLanguage == "fr")
        #expect(defaults.string(forKey: "language") == "fr")
        bilingual.setLanguage("de")
        #expect(bilingual.selectedLanguage == "fr")
    }

    @Test("settings.set is the only write path and update.check starts a user-initiated check")
    func onlySettingsSetWrites() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsJSON)],
            "settings.set": [.ok(#"{"ok":true,"launch_at_login":false,"menu_bar_icon":"grid"}"#)],
            "update.check": [.ok(#"{"ok":true,"state":"available"}"#)],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        await model.handle("choose-menu-bar-icon")
        #expect(server.adminRequestCount(op: "settings.set") == 0)

        await model.handle("toggle-launch-at-login")
        #expect(server.adminRequestCount(op: "settings.set") == 1)
        let args = try #require(server.adminRequest(op: "settings.set")?["args"] as? [String: Any])
        #expect(args["launch_at_login"] as? Bool == false)
        #expect(args["menu_bar_icon"] == nil)
        #expect(args.count == 1)
        #expect(model.launchAtLogin == false)

        await model.handle("settings-check-updates")
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(model.updateState == .available)
    }

    @Test("opens the security route from settings and returns with Back")
    func openSecurityAndBack() {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration), defaults: makeDefaults())
        presenter.show(.settingsUpdates)

        presenter.push(.securityLocalOnly)
        #expect(presenter.currentRoute == .securityLocalOnly)
        #expect(presenter.pop() == .settingsUpdates)
    }
}
