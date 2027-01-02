//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct SettingsUpdateFlowTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.settingsflow.\(UUID().uuidString)") ?? .standard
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

    @Test("the check press caches the payload and renders available")
    func checkPressCachesPayload() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok])
        let announcements = AnnouncementLog()
        let model = makeModel(environment: environment, helper: helper, announcements: announcements)
        await model.panelDidOpen()

        #expect(helper.runCount == 0)
        #expect(announcements.messages.isEmpty)
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.up-to-date")
        #expect(model.controls.first { $0.testID == "update-state" }?.a11yLabelKey == "settings.update-state.a11y")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 0)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.isEnabled == true)

        await model.handle("settings-check-updates")

        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(server.adminRequestCount(op: "update.prepare") == 0)
        #expect(helper.runCount == 0)
        #expect(model.updateState == .available)
        #expect(model.pendingUpdate?.version == "1.2.3")
        #expect(model.staged == false)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 1)
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.available")
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: "state.update.checking", variant: 0)))
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: "state.update.available", variant: 0)))
    }

    @Test("the prepare press sends the cached payload and switches the label to Apply update")
    func preparePressStagesUpdate() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok])
        let announcements = AnnouncementLog()
        let model = makeModel(environment: environment, helper: helper, announcements: announcements)
        await model.panelDidOpen()
        await model.handle("settings-check-updates")

        await model.handle("settings-check-updates")

        let prepare = try #require(server.adminRequest(op: "update.prepare"))
        let args = try #require(prepare["args"] as? [String: Any])
        #expect(args["version"] as? String == "1.2.3")
        #expect(args["asset_url"] as? String == "https://example.invalid/AntonCU.dmg")
        #expect(args["sha256"] as? String == "abc123")
        #expect(args["signature_url"] as? String == "https://example.invalid/AntonCU.sig")
        #expect(server.adminRequestCount(op: "update.prepare") == 1)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(helper.runCount == 0)
        #expect(model.updateState == .available)
        #expect(model.staged == true)
        #expect(model.pendingUpdate?.version == "1.2.3")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 2)
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: "state.update.verifying", variant: 0)))
    }

    @Test("the apply press spawns the helper, refreshes status and clears the pending update")
    func applyPressCompletesFlow() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK), .ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok])
        let announcements = AnnouncementLog()
        let model = makeModel(environment: environment, helper: helper, announcements: announcements)
        await model.panelDidOpen()
        await model.handle("settings-check-updates")
        await model.handle("settings-check-updates")

        await model.handle("settings-check-updates")

        #expect(helper.runCount == 1)
        #expect(server.adminRequestCount(op: "status.get") == 2)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(server.adminRequestCount(op: "update.prepare") == 1)
        #expect(model.updateState == .upToDate)
        #expect(model.pendingUpdate == nil)
        #expect(model.staged == false)
        #expect(model.updateBadgeKey == "state.update.up-to-date")
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.up-to-date")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 0)
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: "state.update.applying", variant: 0)))
        #expect(announcements.messages.contains(LocalizedCopy.variantValue(for: "state.update.up-to-date", variant: 0)))
    }

    @Test("renders applying and disables the control while the helper runs")
    func helperInFlightState() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok], delay: .milliseconds(200))
        let model = makeModel(environment: environment, helper: helper)
        await model.panelDidOpen()
        await model.handle("settings-check-updates")
        await model.handle("settings-check-updates")

        let task = Task { await model.handle("settings-check-updates") }
        for _ in 0 ..< 100 where model.updateState != .applying {
            try await Task.sleep(for: .milliseconds(5))
        }
        #expect(model.updateState == .applying)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.isEnabled == false)
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.applying")
        await task.value
        #expect(model.updateState == .upToDate)
    }

    @Test("caches update.check payload and retries update.prepare after failure")
    func updatePayloadAndFailedRetry() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(availableJSON)],
            "update.prepare": [.error("update_download_failed"), .ok(stagedJSON)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok])
        let model = makeModel(environment: environment, helper: helper)
        await model.panelDidOpen()

        await model.handle("settings-check-updates")
        #expect(model.updateState == .available)
        #expect(model.pendingUpdate != nil)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(server.adminRequestCount(op: "update.prepare") == 0)

        await model.handle("settings-check-updates")
        #expect(model.updateState == .failed)
        #expect(model.pendingUpdate?.version == "1.2.3")
        #expect(model.staged == false)
        #expect(model.writeError == .unexpected(code: "update_download_failed"))
        #expect(model.texts.map(\.copyKey).contains("error.unexpected"))
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 1)
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.failed")
        #expect(server.adminRequestCount(op: "update.prepare") == 1)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(helper.runCount == 0)

        await model.handle("settings-check-updates")
        #expect(server.adminRequestCount(op: "update.prepare") == 2)
        #expect(server.adminRequestCount(op: "update.check") == 1)
        #expect(helper.runCount == 0)
        #expect(model.pendingUpdate?.version == "1.2.3")
        #expect(model.staged == true)
        #expect(model.updateState == .available)
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 2)
    }

    @Test("an up-to-date check clears the pending update")
    func upToDateCheck() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "settings.get": [.ok(settingsOK)],
            "status.get": [.ok(statusOK)],
            "update.check": [.ok(#"{"ok":true,"state":"up-to-date"}"#)],
        ])
        defer { server.stop() }
        let helper = FakeUpdateHelperRunner([.ok])
        let model = makeModel(environment: environment, helper: helper)
        await model.panelDidOpen()

        await model.handle("settings-check-updates")

        #expect(model.updateState == .upToDate)
        #expect(model.pendingUpdate == nil)
        #expect(model.staged == false)
        #expect(model.controls.first { $0.testID == "update-state" }?.valueKey == "state.update.up-to-date")
        #expect(model.controls.first { $0.testID == "settings-check-updates" }?.valueVariant == 0)
        #expect(helper.runCount == 0)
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
        let model = makeModel(environment: environment, helper: FakeUpdateHelperRunner([.ok]))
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
}
