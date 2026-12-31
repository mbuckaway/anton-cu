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

    private func tokenEnsureJSON(
        accessibility: String, screen: String, fullDiskAccess: String = "optional"
    ) -> String {
        """
        {"ok":true,"accessibility":"\(accessibility)","screen_recording":"\(screen)",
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

    private func isImmediateProbe(_ request: [String: Any]) -> Bool {
        guard let args = request["args"] as? [String: Any] else { return false }
        return args["needs_ax"] as? Bool == false
            && args["needs_screen"] as? Bool == false
            && args["needs_fda"] as? Bool == true
            && args["timeout_ms"] == nil
            && args.count == 3
    }

    @Test("permissions.ensure uses the immediate probe and never waits with the 240 s default")
    func ensureUsesImmediateProbe() async throws {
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
        #expect(isImmediateProbe(request))
    }

    @Test("auto-open, card show, step 1 and finish all send the immediate probe")
    func allEnsurePathsUseImmediateProbe() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.guide": [.ok(guideJSON(variant: "legacy_accessibility", pane: "accessibility"))],
            "permissions.ensure": [
                .ok(ensureJSON(accessibility: true, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: false)),
                .ok(ensureJSON(accessibility: true, screen: true)),
            ],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        let autoOpened = await model.autoOpenIfNeeded()
        await model.panelDidOpen()
        await model.turnedOn()
        await model.finish()

        let requests = server.adminRequests(op: "permissions.ensure")
        #expect(autoOpened)
        #expect(requests.count == 4)
        #expect(requests.map(isImmediateProbe) == [true, true, true, true])
        #expect(model.step == .applied)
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

    @Test("Full Disk Access states never drive auto-open; required permissions do", arguments: [
        (fullDiskAccess: "denied", accessibilityGranted: true, screenGranted: true, expectedAutoOpen: false),
        (fullDiskAccess: "absent", accessibilityGranted: true, screenGranted: true, expectedAutoOpen: false),
        (fullDiskAccess: "needs_action", accessibilityGranted: true, screenGranted: true, expectedAutoOpen: false),
        (fullDiskAccess: "denied", accessibilityGranted: true, screenGranted: false, expectedAutoOpen: true),
        (fullDiskAccess: "absent", accessibilityGranted: false, screenGranted: true, expectedAutoOpen: true),
        (fullDiskAccess: "denied", accessibilityGranted: false, screenGranted: false, expectedAutoOpen: true),
    ])
    func fullDiskAccessDoesNotDriveAutoOpen(
        fullDiskAccess: String, accessibilityGranted: Bool, screenGranted: Bool, expectedAutoOpen: Bool
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [
                .ok(ensureJSON(
                    accessibility: accessibilityGranted,
                    screen: screenGranted,
                    fullDiskAccess: fullDiskAccess
                )),
            ],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        let autoOpened = await model.autoOpenIfNeeded()

        #expect(autoOpened == expectedAutoOpen)
        #expect(model.hasMissingRequiredPermission == expectedAutoOpen)
        #expect(model.permissions.requiredGranted == (accessibilityGranted && screenGranted))
        #expect(model.permissions.fullDiskAccess != .granted)
        #expect(model.missingPermissionKeys.isEmpty == (accessibilityGranted && screenGranted))
    }

    @Test("required permission string tokens trigger auto-open and name the missing permission", arguments: [
        (accessibility: "denied", screen: "granted", missingKeys: ["onboarding.accessibility"]),
        (accessibility: "absent", screen: "granted", missingKeys: ["onboarding.accessibility"]),
        (accessibility: "needs_action", screen: "granted", missingKeys: ["onboarding.accessibility"]),
        (accessibility: "missing", screen: "granted", missingKeys: ["onboarding.accessibility"]),
        (accessibility: "granted", screen: "denied", missingKeys: ["onboarding.screen-recording"]),
        (accessibility: "granted", screen: "absent", missingKeys: ["onboarding.screen-recording"]),
        (accessibility: "granted", screen: "needs_action", missingKeys: ["onboarding.screen-recording"]),
        (accessibility: "granted", screen: "missing", missingKeys: ["onboarding.screen-recording"]),
        (accessibility: "needs_action", screen: "absent",
         missingKeys: ["onboarding.accessibility", "onboarding.screen-recording"]),
    ])
    func requiredPermissionStringTokensTriggerAutoOpen(
        accessibility: String, screen: String, missingKeys: [String]
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, admin: [
            "permissions.ensure": [.ok(tokenEnsureJSON(accessibility: accessibility, screen: screen))],
        ])
        defer { server.stop() }
        let model = OnboardingModel(client: environment.client(), defaults: makeDefaults())

        let autoOpened = await model.autoOpenIfNeeded()

        #expect(autoOpened)
        #expect(model.hasMissingRequiredPermission)
        #expect(model.missingPermissionKeys == missingKeys)
        #expect(!model.missingPermissionKeys.isEmpty)
    }
}
