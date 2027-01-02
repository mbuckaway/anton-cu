//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SettingsInteractionTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.settingsinteraction.\(UUID().uuidString)") ?? .standard
    }

    private func makeServer(
        _ environment: TestEnvironment, admin: [String: [FakeAdminReply]], delay: UInt32 = 0
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        configuration.adminDelayMicroseconds = delay
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    private let settingsOK = #"{"ok":true,"launch_at_login":true,"menu_bar_icon":"shield"}"#
    private let statusOK = #"{"ok":true,"runtime_version":"0.7.10","status":"listening"}"#
    private let availableJSON = """
    {"ok":true,"state":"available","version":"1.2.3","asset_url":"https://example.invalid/AntonCU.dmg",
     "sha256":"abc123","signature_url":"https://example.invalid/AntonCU.sig"}
    """

    @Test("disables the update control while a request is in flight")
    func busyStateDisablesControl() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
        ], delay: 350_000)
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(receiveTimeout: 15), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        let task = Task { await model.handle("settings-check-updates") }
        for _ in 0 ..< 100 where !model.isUpdating {
            try await Task.sleep(for: .milliseconds(5))
        }
        #expect(model.isUpdating)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.isEnabled == false)
        await task.value
        #expect(!model.isUpdating)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.isEnabled == true)
        #expect(server.adminRequestCount(op: "update.check") == 1)
    }

    @Test("choose-language persists the next valid localization shell-locally")
    func chooseLanguageHandled() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let model = SettingsModel(
            client: environment.client(), defaults: defaults, availableLocalizations: ["en", "fr"]
        )
        await model.panelDidOpen()
        #expect(model.selectedLanguage == "en")

        await model.handle("choose-language")
        #expect(model.selectedLanguage == "fr")
        #expect(defaults.string(forKey: "language") == "fr")
        #expect(server.adminRequestCount(op: "settings.set") == 0)

        await model.handle("choose-language")
        #expect(model.selectedLanguage == "en")
        #expect(defaults.string(forKey: "language") == "en")
        model.setLanguage("de")
        #expect(model.selectedLanguage == "en")

        let english = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        #expect(english.controls.first { $0.testID == "choose-language" }?.isVisible == false)
        english.setLanguage("fr")
        #expect(english.selectedLanguage == "en")
    }

    @Test("settings write errors render a copy key and hidden panels issue no requests")
    func writeErrorAndVisibility() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "settings.set": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        await model.handle("toggle-launch-at-login")
        #expect(model.writeError == .invalidRequest)
        #expect(model.launchAtLogin == true)
        #expect(model.texts.map(\.copyKey).contains("error.invalid_request"))

        model.panelDidHide()
        let requests = server.adminRequestCount(op: "settings.set")
        await model.handle("toggle-launch-at-login")
        await model.handle("choose-menu-bar-icon")
        #expect(server.adminRequestCount(op: "settings.set") == requests)
    }
}
