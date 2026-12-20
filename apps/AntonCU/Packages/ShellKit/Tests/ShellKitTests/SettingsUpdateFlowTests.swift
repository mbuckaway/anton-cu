//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SettingsUpdateFlowTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.settingsflow.\(UUID().uuidString)") ?? .standard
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

    @Test("caches update.check payload and sends it to update.prepare, retrying prepare after failure")
    func updatePayloadAndFailedRetry() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.error("invalid_request"), .ok(#"{"ok":true,"state":"applying"}"#)],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        await model.handle("settings-check-updates")
        #expect(model.updateState == .available)
        #expect(model.pendingUpdate != nil)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(server.adminRequestCount(op: "update.prepare") == 0)

        await model.handle("settings-check-updates")
        let first = try #require(server.adminRequest(op: "update.prepare"))
        let args = try #require(first["args"] as? [String: Any])
        #expect(args["version"] as? String == "1.2.3")
        #expect(args["asset_url"] as? String == "https://example.invalid/AntonCU.dmg")
        #expect(args["sha256"] as? String == "abc123")
        #expect(args["signature_url"] as? String == "https://example.invalid/AntonCU.sig")
        #expect(model.updateState == .failed)
        #expect(model.writeError == .invalidRequest)
        #expect(server.adminRequestCount(op: "update.prepare") == 1)
        #expect(server.adminRequestCount(op: "update.check") == 1)

        await model.handle("settings-check-updates")
        #expect(server.adminRequestCount(op: "update.prepare") == 2)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        let second = try #require(server.adminRequests(op: "update.prepare").last)
        #expect(second["args"] is [String: Any])
        #expect(model.updateState == .applying)
    }

    @Test("a failing update.check renders failed with no retry loop and an error copy key")
    func failedUpdateCheckNoRetryLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = SettingsModel(
            client: environment.client(), defaults: makeDefaults(), availableLocalizations: ["en"]
        )
        await model.panelDidOpen()

        await model.handle("settings-check-updates")

        #expect(model.updateState == .failed)
        #expect(model.writeError == .invalidRequest)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(model.texts.map(\.copyKey).contains("error.invalid_request"))
        #expect(model.pendingUpdate == nil)
        await Task.yield()
        #expect(server.adminRequestCount(op: "update.check") == 1)
        await model.handle("settings-check-updates")
        #expect(server.adminRequestCount(op: "update.check") == 2)
    }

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
            client: environment.client(receiveTimeout: 2), defaults: makeDefaults(), availableLocalizations: ["en"]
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
        await model.handle("choose-menu-bar-icon")
        #expect(server.adminRequestCount(op: "settings.set") == requests)
    }
}
