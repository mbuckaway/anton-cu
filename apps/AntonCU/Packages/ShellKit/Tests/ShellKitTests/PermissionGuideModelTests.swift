//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
// swiftlint:disable:next type_body_length
@Suite(.serialized) struct PermissionGuideModelTests {
    private typealias Support = PermissionGuideTestSupport
    private typealias Actions = PermissionGuideActionRecorder
    private typealias Sink = PermissionGuideTaskSink
    private typealias Sleeper = PermissionGuideSleeper

    @Test("derives the starting phase from the permission values", arguments: [
        (false, false, PermissionGuidePhase.accessibility),
        (false, true, .accessibility),
        (true, false, .screenRecording),
        (true, true, .done),
    ])
    func initialPhaseFromPermissions(
        accessibility: Bool, screen: Bool, expected: PermissionGuidePhase
    ) throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)

        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: accessibility, screen: screen)
        )

        #expect(model.phase == expected)
        #expect(model.isUserStarted)
        #expect(!model.isVisible)
        #expect(model.variant == .legacyAccessibility)
        #expect(model.guidePane == .accessibility)
    }

    @Test("follows the service variant and pane tokens")
    func beginAdoptsServiceVariantAndPane() throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)

        model.begin(
            variant: .systemAppProtectionOverride,
            pane: .systemAppProtectionOverride,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )

        #expect(model.variantIndex == 1)
        #expect(!model.showsDragAffordance)
        #expect(model.guidePane == .systemAppProtectionOverride)
        #expect(model.phase == .accessibility)
    }

    @Test("polls immediately then sleeps 0.5 seconds with the immediate probe")
    func refreshLoopUsesHalfSecondCadenceAndImmediateProbe() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [
                .ok(Support.ensureJSON(accessibility: false, screen: false)),
                .ok(Support.ensureJSON(accessibility: true, screen: false)),
            ],
        ])
        defer { server.stop() }
        let sleeper = Sleeper(throwAfter: 2)
        let sink = Sink()
        let actions = Actions()
        let model = Support.makeModel(environment, sleeper: sleeper, sink: sink, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()
        #expect(sink.bodies.count == 1)

        await sink.run(at: 0)

        #expect(sleeper.durations == [.milliseconds(500), .milliseconds(500)])
        #expect(server.adminRequestCount(op: "permissions.ensure") == 2)
        let requests = server.adminRequests(op: "permissions.ensure")
        for request in requests {
            let args = try #require(request["args"] as? [String: Any])
            #expect(args["needs_ax"] as? Bool == false)
            #expect(args["needs_screen"] as? Bool == false)
            #expect(args["timeout_ms"] == nil)
            #expect(args.count == 2)
        }
        #expect(model.permissions.accessibility == .granted)
        #expect(model.lastError == nil)
        #expect(actions.panes == [.screenRecording])
        #expect(model.phase == .screenRecording)
    }

    @Test("never refreshes while the guide panel is hidden")
    func refreshLoopDoesNothingWhileHidden() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        let sleeper = Sleeper(throwAfter: 1)
        let sink = Sink()
        let model = Support.makeModel(environment, sleeper: sleeper, sink: sink)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        #expect(sink.bodies.isEmpty)

        model.panelDidShow()
        model.panelDidHide()
        await sink.run(at: 0)

        #expect(sleeper.durations.isEmpty)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 0)
        #expect(!model.isVisible)
    }

    @Test("stops refreshing after the panel hides mid-sleep")
    func panelDidHideStopsRefreshLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: false, screen: false))],
        ])
        defer { server.stop() }
        var model: PermissionGuideModel?
        let sleeper = Sleeper(onSleep: { model?.panelDidHide() })
        let sink = Sink()
        let created = Support.makeModel(environment, sleeper: sleeper, sink: sink)
        model = created
        created.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        created.panelDidShow()

        await sink.run(at: 0)

        #expect(sleeper.durations == [.milliseconds(500)])
        #expect(server.adminRequestCount(op: "permissions.ensure") == 1)
        #expect(!created.isVisible)
    }

    @Test("holds the Done state for one second before closing")
    func doneHoldWaitsOneSecondThenCloses() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        let sleeper = Sleeper()
        let sink = Sink()
        let actions = Actions()
        let model = Support.makeModel(environment, sleeper: sleeper, sink: sink, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()
        #expect(sink.bodies.count == 1)

        await model.refreshOnce()
        #expect(sink.bodies.count == 2)
        #expect(model.phase == .done)
        #expect(actions.done == 0)
        await sink.run(at: 1)

        #expect(sleeper.durations == [.seconds(1)])
        #expect(actions.done == 1)
        #expect(actions.panes.isEmpty)
    }

    @Test("does not close after the Done hold when the guide was hidden")
    func doneHoldSkipsCloseWhenHidden() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        let sleeper = Sleeper()
        let sink = Sink()
        let actions = Actions()
        let model = Support.makeModel(environment, sleeper: sleeper, sink: sink, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()
        await model.refreshOnce()

        model.panelDidHide()
        await sink.run(at: 1)

        #expect(actions.done == 0)
        #expect(model.phase == .done)
    }

    @Test("applies the relaunch action only in the Screen Recording phase", arguments: [
        (false, false, 0),
        (true, false, 1),
        (true, true, 0),
    ])
    func applyRelaunchesOnlyForScreenRecording(
        accessibility: Bool, screen: Bool, expectedApplies: Int
    ) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let actions = Actions()
        let model = Support.makeModel(environment, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: accessibility, screen: screen)
        )

        await model.handle("permissions-apply")

        #expect(actions.applied == expectedApplies)
    }

    @Test("surfaces a probe error without changing the permissions")
    func refreshSurfacesServiceError() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.error("invalid_request")],
        ])
        defer { server.stop() }
        let model = Support.makeModel(environment)
        let initial = Support.snapshot(accessibility: false, screen: false)
        model.begin(variant: .legacyAccessibility, pane: .accessibility, permissions: initial)

        await model.refreshOnce()

        #expect(model.lastError == .invalidRequest)
        #expect(model.permissions == initial)
        #expect(model.phase == .accessibility)
    }

    @Test("reports a malformed probe reply")
    func refreshReportsMalformedReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok("not json")],
        ])
        defer { server.stop() }
        let model = Support.makeModel(environment)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )

        await model.refreshOnce()

        #expect(model.lastError == .unexpected(code: "malformed_reply"))
    }

    @Test("has no variant or drag affordance before a session starts")
    func noVariantBeforeSession() throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)

        #expect(model.variant == nil)
        #expect(model.variantIndex == 0)
        #expect(!model.showsDragAffordance)
        #expect(model.titleKey == "onboarding.guide")
        #expect(!model.isUserStarted)
    }

    @Test("notifies the panel when the phase changes")
    func phaseChangeCallback() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [
                .ok(Support.ensureJSON(accessibility: true, screen: false)),
                .ok(Support.ensureJSON(accessibility: true, screen: true)),
            ],
        ])
        defer { server.stop() }
        let model = Support.makeModel(environment)
        var changes = 0
        model.onPhaseChanged = { changes += 1 }
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()

        await model.refreshOnce()
        #expect(model.phase == .screenRecording)
        #expect(changes == 1)
        await model.refreshOnce()
        #expect(model.phase == .done)
        #expect(changes == 2)
        model.endSession()
        #expect(model.phase == .accessibility)
        #expect(changes == 3)
        #expect(model.variant == nil)
    }
}
