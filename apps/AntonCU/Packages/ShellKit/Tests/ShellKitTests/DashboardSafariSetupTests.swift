//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct DashboardSafariSetupTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[]},
     "recording":{"state":"idle"},"update":{"state":"idle"}}
    """

    private func makeServer(
        _ environment: TestEnvironment, admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    private func baseReplies() -> [String: [FakeAdminReply]] {
        [
            "status.get": [.ok(Self.statusJSON)],
            "mcp.safari.set": [.ok(#"{"ok":true}"#)],
            "mcp.safari.check": [.ok(#"{"ok":true,"state":"enabled"}"#)],
        ]
    }

    @Test("toggling Safari MCP opens the setup dialog and close/done transition to the restart dialog")
    func setupDialogOpenCloseAndDone() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: baseReplies())
        defer { server.stop() }
        var launchDateCalls = 0
        let model = DashboardModel(
            client: environment.client(),
            safariLaunchDate: {
                launchDateCalls += 1
                return Date(timeIntervalSince1970: 1000)
            },
            openSafari: {}
        )
        await model.panelDidOpen()

        await model.handle("toggle-safari-mcp")
        #expect(model.safariMCPEnabled)
        #expect(model.safariSetupOpen)
        #expect(!model.restartPending)
        #expect(server.adminRequestCount(op: "mcp.safari.set") == 1)
        #expect(server.adminRequestCount(op: "mcp.safari.enable") == 0)
        #expect(model.controls.first { $0.testID == "safari-setup-dialog" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "restart-safari-dialog" }?.isVisible == false)

        await model.handle("close-safari-setup")
        #expect(!model.safariSetupOpen)
        #expect(!model.restartPending)

        await model.handle("open-safari-setup")
        #expect(model.safariSetupOpen)
        let callsBeforeDone = launchDateCalls
        await model.handle("safari-setup-done")
        #expect(!model.safariSetupOpen)
        #expect(model.restartPending)
        #expect(launchDateCalls == callsBeforeDone + 1)
        #expect(model.controls.first { $0.testID == "restart-safari-dialog" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "check-safari-automation" }?.isEnabled == false)
    }

    @Test("restart dialog handles open Safari, dismiss, Check Again and the automation check")
    func restartDialogOpenDismissCheckAgain() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: baseReplies())
        defer { server.stop() }
        var launchDateCalls = 0
        var currentLaunch = Date(timeIntervalSince1970: 1000)
        var opened = 0
        let model = DashboardModel(
            client: environment.client(),
            safariLaunchDate: {
                launchDateCalls += 1
                return currentLaunch
            },
            openSafari: { opened += 1 }
        )
        await model.panelDidOpen()
        await model.handle("open-safari-setup")
        await model.handle("safari-setup-done")

        await model.handle("check-safari-automation")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 0)
        await model.handle("open-safari")
        #expect(opened == 1)
        #expect(model.restartPending)
        await model.handle("dismiss-restart-safari")
        #expect(!model.restartPending)
        #expect(model.actionError == nil)

        await model.handle("toggle-safari-mcp")
        #expect(model.safariMCPEnabled)
        #expect(model.safariSetupOpen)
        await model.handle("safari-setup-done")
        #expect(model.restartPending)
        currentLaunch = Date(timeIntervalSince1970: 2000)
        let callsBefore = launchDateCalls
        await model.handle("check-safari-restart")
        #expect(launchDateCalls == callsBefore + 1)
        #expect(!model.restartPending)
        #expect(model.safariAutomationKey == "state.safari-automation.not-verified")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 0)
        #expect(model.controls.first { $0.testID == "check-safari-automation" }?.isEnabled == true)

        await model.handle("check-safari-automation")
        #expect(server.adminRequestCount(op: "mcp.safari.check") == 1)
        #expect(model.safariAutomationKey == "state.safari-automation.enabled")
    }

    @Test("setup dialog exposes the approved controls and visibility")
    func setupDialogControlShape() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: baseReplies())
        defer { server.stop() }
        let model = DashboardModel(client: environment.client(), openSafari: {})
        await model.panelDidOpen()

        let ids = model.controls.map(\.testID)
        let checkIndex = try #require(ids.firstIndex(of: "check-safari-automation"))
        #expect(Array(ids[(checkIndex + 1)...].prefix(8)) == [
            "open-safari-setup", "safari-setup-dialog", "close-safari-setup", "safari-setup-done",
            "safari-automation-steps", "open-safari-settings", "safari-driver-optional",
            "copy-safaridriver-enable",
        ])
        let open = try #require(model.controls.first { $0.testID == "open-safari-setup" })
        #expect(open.role == "button")
        #expect(open.kind == "button")
        #expect(open.copyKey == "panel.open-safari-setup")
        #expect(open.isVisible)
        let hidden = [
            "safari-setup-dialog", "close-safari-setup", "safari-setup-done", "safari-automation-steps",
            "open-safari-settings", "safari-driver-optional", "copy-safaridriver-enable",
        ]
        for id in hidden {
            #expect(model.controls.first { $0.testID == id }?.isVisible == false)
        }

        await model.handle("open-safari-setup")
        let dialog = try #require(model.controls.first { $0.testID == "safari-setup-dialog" })
        #expect(dialog.role == "dialog")
        #expect(dialog.kind == "dialog")
        #expect(dialog.copyKey == "panel.safari-setup-dialog")
        #expect(dialog.isVisible)
        let steps = try #require(model.controls.first { $0.testID == "safari-automation-steps" })
        #expect(steps.role == "list")
        #expect(steps.kind == "list")
        #expect(steps.copyKey == "panel.safari-automation-steps")
        #expect(steps.isVisible)
        let optional = try #require(model.controls.first { $0.testID == "safari-driver-optional" })
        #expect(optional.role == "status")
        #expect(optional.kind == "text")
        #expect(optional.copyKey == "panel.safari-driver-optional")
        let settings = try #require(model.controls.first { $0.testID == "open-safari-settings" })
        #expect(settings.copyKey == "panel.open-safari-settings")
        #expect(settings.isVisible)
        let copyControl = try #require(model.controls.first { $0.testID == "copy-safaridriver-enable" })
        #expect(copyControl.copyKey == "panel.copy-safaridriver-enable")
        #expect(copyControl.valueVariant == 0)
        #expect(copyControl.isVisible)
    }

    @Test("setup dialog copies the literal enable command and opens Safari Settings")
    func setupDialogCopyAndOpenSafari() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: baseReplies())
        defer { server.stop() }
        var copied: [String] = []
        var announcements: [String] = []
        var opened = 0
        let model = DashboardModel(
            client: environment.client(),
            copy: { text in
                copied.append(text)
                return true
            },
            openSafari: { opened += 1 },
            announce: { announcements.append($0) }
        )
        await model.panelDidOpen()
        await model.handle("open-safari-setup")

        await model.handle("copy-safaridriver-enable")
        #expect(copied == ["/usr/bin/safaridriver --enable"])
        #expect(model.controls.first { $0.testID == "copy-safaridriver-enable" }?.valueVariant == 1)
        #expect(announcements == [
            LocalizedCopy.variantValue(for: "panel.copy-safaridriver-enable", variant: 1),
        ])

        await model.handle("open-safari-settings")
        #expect(opened == 1)
        #expect(server.adminRequestCount(op: "mcp.safari.set") == 0)
        #expect(server.adminRequestCount(op: "mcp.safari.enable") == 0)
        #expect(model.safariSetupOpen)
    }
}
