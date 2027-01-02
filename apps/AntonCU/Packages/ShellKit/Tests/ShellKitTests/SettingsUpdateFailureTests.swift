//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SettingsUpdateFailureTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.updatefailure.\(UUID().uuidString)") ?? .standard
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

    private func makeModel(
        environment: TestEnvironment,
        helper: FakeUpdateHelperRunner,
        announcements: AnnouncementLog = AnnouncementLog()
    ) -> SettingsModel {
        SettingsModel(
            client: environment.client(receiveTimeout: 15),
            defaults: makeDefaults(),
            availableLocalizations: ["en"],
            updateHelper: helper,
            announce: { announcements.add($0) }
        )
    }

    private let settingsOK = #"{"ok":true,"launch_at_login":true,"menu_bar_icon":"shield"}"#
    private let statusOK = #"{"ok":true,"runtime_version":"0.7.10","status":"listening"}"#
    private let availableJSON = """
    {"ok":true,"state":"available","version":"1.2.3","asset_url":"https://example.invalid/AntonCU.dmg",
     "sha256":"abc123","signature_url":"https://example.invalid/AntonCU.sig"}
    """
    private let stagedJSON = #"{"ok":true,"state":"available","staged":true}"#

    @Test(
        "blocked apply renders the blocked copy and keeps Apply update available",
        arguments: [
            ("update_blocked_recording", "state.update.blocked-recording"),
            ("update_blocked_operation", "state.update.blocked-operation"),
        ]
    )
    func blockedApply(code: String, copyKey: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.failed(errorCode: code)])
        let announcements = AnnouncementLog()
        let model = makeModel(environment: environment, helper: helper, announcements: announcements)
        await model.panelDidOpen()
        await model.handle("settings-check-updates")
        await model.handle("settings-check-updates")

        await model.handle("settings-check-updates")

        let badge = try #require(model.controls.first { $0.testID == "update-state" })
        let button = try #require(model.controls.first { $0.testID == "settings-check-updates" })
        #expect(helper.runCount == 1)
        #expect(model.updateState == .available)
        #expect(model.staged == true)
        #expect(model.updateBadgeKey == copyKey)
        #expect(badge.valueKey == copyKey)
        #expect(button.isEnabled == true)
        #expect(button.valueVariant == 2)
        #expect(model.writeError == nil)
        #expect(server.adminRequestCount(op: "status.get") == 1)
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: copyKey, variant: 0)))
        let copy = try #require(try CatalogFixture.value(for: copyKey))
        #expect(!copy.isEmpty)
        await Task.yield()
        #expect(helper.runCount == 1)
    }

    @Test(
        "other helper failures render failed with an error copy",
        arguments: [
            (UpdateHelperOutcome.failed(errorCode: "update_apply_failed"), "update_apply_failed"),
            (.launchFailed, "update_helper_launch_failed"),
            (.timedOut, "update_helper_timed_out"),
            (.malformedOutput, "update_helper_malformed_output"),
        ]
    )
    func helperFailure(outcome: UpdateHelperOutcome, expectedCode: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([outcome])
        let model = makeModel(environment: environment, helper: helper)
        await model.panelDidOpen()
        await model.handle("settings-check-updates")
        await model.handle("settings-check-updates")

        await model.handle("settings-check-updates")

        #expect(helper.runCount == 1)
        #expect(model.updateState == .failed)
        #expect(model.writeError == .unexpected(code: expectedCode))
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.failed")
        #expect(model.texts.map(\.copyKey).contains("error.unexpected"))
        #expect(server.adminRequestCount(op: "status.get") == 1)
        await Task.yield()
        #expect(helper.runCount == 1)
    }
}
