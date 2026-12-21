//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct OnboardingPermissionProbeTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.probes.\(UUID().uuidString)") ?? .standard
    }

    private func guideJSON(variant: String, pane: String) -> String {
        """
        {"ok":true,"variant":"\(variant)","pane":"\(pane)",
         "permissions":{"accessibility":true,"screen_recording":false,
           "input_monitoring":"not_required","full_disk_access":"optional"}}
        """
    }

    private func ensureJSON(
        accessibility: Bool, screen: Bool, fullDiskAccess: String = "optional"
    ) -> String {
        """
        {"ok":true,"accessibility":\(accessibility),"screen_recording":\(screen),
         "input_monitoring":"not_required","full_disk_access":"\(fullDiskAccess)"}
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

    @Test("permissions.ensure requests accessibility, screen recording and Full Disk Access")
    func ensureRequestsAllPermissionProbes() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [.ok(ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        await model.panelDidOpen()

        let request = try #require(server.adminRequest(op: "permissions.ensure"))
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["needs_ax"] as? Bool == true)
        #expect(args["needs_screen"] as? Bool == true)
        #expect(args["needs_fda"] as? Bool == true)
        #expect(args.count == 3)
    }

    @Test("a missing Full Disk Access state never blocks permissions-finish")
    func missingFullDiskAccessDoesNotBlockFinish() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [
                .ok(ensureJSON(accessibility: true, screen: true, fullDiskAccess: "denied")),
            ],
        ])
        defer { server.stop() }
        let defaults = makeDefaults()
        let model = OnboardingModel(client: environment.client(), defaults: defaults)
        await model.panelDidOpen()
        await model.handle("permissions-turned-on")

        await model.handle("permissions-finish")

        #expect(model.permissions.fullDiskAccess == .missing)
        #expect(model.permissions.requiredGranted)
        #expect(model.missingPermissionKeys.isEmpty)
        #expect(model.step == .applied)
        #expect(defaults.bool(forKey: OnboardingModel.completedKey))
    }

    @Test("a missing Full Disk Access state never triggers auto-open", arguments: [
        ("denied", true, false),
        ("absent", true, false),
        ("denied", false, true),
    ])
    func missingFullDiskAccessAutoOpen(
        fullDiskAccess: String, screenGranted: Bool, expectedAutoOpen: Bool
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [
                .ok(ensureJSON(accessibility: true, screen: screenGranted, fullDiskAccess: fullDiskAccess)),
            ],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        let autoOpened = await model.autoOpenIfNeeded()

        #expect(autoOpened == expectedAutoOpen)
        #expect(model.permissions.requiredGranted == screenGranted)
        #expect(model.permissions.fullDiskAccess != .granted)
    }
}
