//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct DashboardPermissionSummaryTests {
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

    private func statusJSON(accessibility: Bool, screen: Bool) -> String {
        """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":\(accessibility),"screen_recording":\(screen),
           "input_monitoring":"not_required","full_disk_access":"needs_action"},
         "desktop_access":{"state":"available","enabled":true},
         "agents":{"state":"available","detected":[]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
    }

    private let statusWithoutPermissions = """
    {"ok":true,"runtime_version":"0.7.10","status":"listening",
     "permissions":{"state":"available","input_monitoring":"not_required","full_disk_access":"needs_action"},
     "desktop_access":{"state":"available","enabled":true},
     "agents":{"state":"available","detected":[]},
     "recording":{"state":"idle"},"update":{"state":"idle"}}
    """

    @Test("binds the dashboard permissions summary to status.get permission state", arguments: [
        (true, true, 0, "Accessibility and Screen Recording are granted."),
        (true, false, 1, "Screen Recording is missing. Accessibility is granted."),
        (false, true, 2, "Accessibility is missing. Screen Recording is granted."),
        (false, false, 3, "Accessibility and Screen Recording are missing."),
    ])
    func permissionSummaryReflectsStatus(
        accessibility: Bool, screen: Bool, variant: Int, expectedCopy: String
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(accessibility: accessibility, screen: screen))],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        #expect(model.permissionSummaryKey == "panel.permissions.summary")
        #expect(model.permissionSummaryVariant == variant)
        let copy = try #require(try CatalogFixture.value(for: "panel.permissions.summary"))
        let variants = copy.components(separatedBy: " / ")
        #expect(variants.count == 6)
        #expect(variants.indices.contains(variant))
        #expect(variants[variant] == expectedCopy)
    }

    @Test("shows the checking summary before status.get returns")
    func permissionSummaryCheckingBeforeLoad() throws {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let model = DashboardModel(client: UDSClient(configuration: configuration))

        #expect(model.permissionSummaryVariant == 4)
        let copy = try #require(try CatalogFixture.value(for: "panel.permissions.summary"))
        let variants = copy.components(separatedBy: " / ")
        #expect(variants.indices.contains(4))
        #expect(variants[4] == "Checking permissions…")
    }

    @Test("shows the unavailable summary when status.get fails")
    func permissionSummaryUnavailableOnStatusError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = DashboardModel(client: environment.client(maxAttempts: 1))

        await model.panelDidOpen()

        #expect(model.statusError == .disconnected)
        #expect(model.permissionSummaryVariant == 5)
        let copy = try #require(try CatalogFixture.value(for: "panel.permissions.summary"))
        let variants = copy.components(separatedBy: " / ")
        #expect(variants.indices.contains(5))
        #expect(variants[5] == "Permissions could not be checked.")
    }

    @Test("treats a status.get reply without permission values as unavailable")
    func permissionSummaryUnavailableForUnknownValues() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: ["status.get": [.ok(statusWithoutPermissions)]])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        #expect(model.permissionSummaryVariant == 5)
    }

    @Test("DashboardView binds the permission summary and Grant permissions to the presenter guide flow")
    func dashboardViewBindsPermissionSummary() throws {
        let viewSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/DashboardView.swift"
        )

        #expect(viewSource.contains("model.permissionSummaryKey"))
        #expect(viewSource.contains("model.permissionSummaryVariant"))
        #expect(!viewSource.contains("\"panel.permissions.summary\""))
        #expect(viewSource.contains("presenter.beginPermissionGuide(from: .dashboard)"))
        #expect(viewSource.contains("model.showsPermissionsSection"))
        #expect(!viewSource.contains("raiseOnboarding"))
    }

    @Test("hides the permissions section only when both required permissions are granted", arguments: [
        (true, true, false),
        (true, false, true),
        (false, true, true),
        (false, false, true),
    ])
    func permissionsSectionVisibility(
        accessibility: Bool, screen: Bool, visible: Bool
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "status.get": [.ok(statusJSON(accessibility: accessibility, screen: screen))],
        ])
        defer { server.stop() }
        let model = DashboardModel(client: environment.client())

        await model.panelDidOpen()

        let grant = try #require(model.controls.first { $0.testID == "grant-permissions" })
        #expect(model.showsPermissionsSection == visible)
        #expect(grant.isVisible == visible)
        #expect(model.controls.count == 35)
    }

    @Test("shows the permissions section before status.get returns and when status fails")
    func permissionsSectionBeforeLoadAndOnError() async throws {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let model = DashboardModel(client: UDSClient(configuration: configuration))
        #expect(model.showsPermissionsSection)

        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let offline = DashboardModel(client: environment.client(maxAttempts: 1))
        await offline.panelDidOpen()
        #expect(offline.statusError == .disconnected)
        #expect(offline.showsPermissionsSection)
        #expect(offline.controls.first { $0.testID == "grant-permissions" }?.isVisible == true)
    }
}
