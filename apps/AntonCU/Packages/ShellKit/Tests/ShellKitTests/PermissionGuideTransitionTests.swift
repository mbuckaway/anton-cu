//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct PermissionGuideTransitionTests {
    private typealias Support = PermissionGuideTestSupport
    private typealias Actions = PermissionGuideActionRecorder
    private typealias Sink = PermissionGuideTaskSink

    @Test("opens the Screen Recording pane once on the Accessibility flip")
    func accessibilityFlipOpensNextPaneOnce() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let actions = Actions()
        let model = Support.makeModel(environment, actions: actions)
        model.begin(
            variant: .systemAppProtectionOverride,
            pane: .systemAppProtectionOverride,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()

        await model.refreshOnce()
        await model.refreshOnce()

        #expect(actions.panes == [.screenRecording])
        #expect(model.phase == .screenRecording)
        #expect(server.adminRequestCount(op: "permissions.ensure") == 2)
    }

    @Test("records the Accessibility flip while hidden without opening a pane")
    func hiddenGuideNeverOpensNextPane() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let actions = Actions()
        let model = Support.makeModel(environment, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )

        await model.refreshOnce()

        #expect(actions.panes.isEmpty)
        #expect(model.phase == .accessibility)
        #expect(model.permissions.accessibility == .granted)
    }

    @Test("never opens a pane when the guide was not user-started")
    func notUserStartedNeverOpensNextPane() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: false))],
        ])
        defer { server.stop() }
        let actions = Actions()
        let model = Support.makeModel(environment, actions: actions)
        model.panelDidShow()

        await model.refreshOnce()

        #expect(actions.panes.isEmpty)
        #expect(!model.isUserStarted)
        #expect(model.phase == .accessibility)
    }

    @Test("moves to Done without opening a pane when both permissions are already granted")
    func bothGrantedMovesToDone() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try Support.makeServer(environment, admin: [
            "permissions.ensure": [.ok(Support.ensureJSON(accessibility: true, screen: true))],
        ])
        defer { server.stop() }
        let actions = Actions()
        let sink = Sink()
        let model = Support.makeModel(environment, sink: sink, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )
        model.panelDidShow()

        await model.refreshOnce()

        #expect(model.phase == .done)
        #expect(actions.panes.isEmpty)
        #expect(sink.bodies.count == 2)
    }
}
