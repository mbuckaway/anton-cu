//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
private final class AnnouncementSpy {
    private(set) var messages: [String] = []

    func announce(_ message: String) {
        messages.append(message)
    }
}

@MainActor
@Suite(.serialized) struct DashboardLaunchAgentTests {
    static let statusJSON = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","accessibility":true,"screen_recording":false,
       "input_monitoring":"not_required","full_disk_access":"needs_action"},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[
       {"id":"claude","enabled":true,"installed":true},
       {"id":"codex","enabled":true,"installed":true},
       {"id":"gemini","enabled":true,"installed":true},
       {"id":"kimi","enabled":true,"installed":true}]},
     "recording":{"state":"idle"},"update":{"state":"idle"}}
    """

    private func makeServer(_ environment: TestEnvironment) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = ["status.get": [.ok(Self.statusJSON)]]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @Test(
        "announces the launch-agent notice when the panel opens for a problem status",
        arguments: [
            AgentRegistrationStatus.requiresApproval, .notRegistered, .notFound, .failed("Registration failed."),
        ]
    )
    func launchAgentNoticeSurfacedOnPanelOpen(status: AgentRegistrationStatus) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment)
        defer { server.stop() }
        let spy = AnnouncementSpy()
        let model = DashboardModel(client: environment.client(), announce: { spy.announce($0) })
        #expect(model.launchAgentStatus == nil)
        #expect(model.launchAgentNoticeKey == nil)
        model.setLaunchAgentStatus(status)

        await model.panelDidOpen()

        let expected = try #require(AgentLaunchNotice.message(for: status))
        #expect(model.launchAgentNoticeKey == AgentLaunchNotice.unregisteredKey)
        #expect(spy.messages == [expected])
    }

    @Test(
        "stays silent on panel open when the launch agent is healthy",
        arguments: [AgentRegistrationStatus.registered, .enabled]
    )
    func launchAgentHealthyIsSilent(status: AgentRegistrationStatus) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment)
        defer { server.stop() }
        let spy = AnnouncementSpy()
        let model = DashboardModel(client: environment.client(), announce: { spy.announce($0) })
        model.setLaunchAgentStatus(status)

        await model.panelDidOpen()

        #expect(model.launchAgentNoticeKey == nil)
        #expect(spy.messages.isEmpty)
        #expect(server.adminRequestCount(op: "status.get") == 1)
    }

    @Test(
        "includes the launch-agent notice key in the dashboard texts only for problem statuses",
        arguments: [
            (AgentRegistrationStatus.requiresApproval, true),
            (.failed("Registration failed."), true),
            (.registered, false),
            (.enabled, false),
        ]
    )
    func dashboardTextsSurfaceLaunchAgentNotice(status: AgentRegistrationStatus, expectsNotice: Bool) {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let defaults = UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.dashboard.\(UUID().uuidString)")
            ?? .standard
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration), defaults: defaults)
        presenter.setLaunchAgentStatus(status)
        let view = DashboardView(model: presenter.dashboard, presenter: presenter)

        #expect(view.texts.map(\.copyKey).contains(AgentLaunchNotice.unregisteredKey) == expectsNotice)
    }
}
