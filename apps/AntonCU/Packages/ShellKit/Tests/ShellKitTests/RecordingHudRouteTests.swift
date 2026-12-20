//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct RecordingHudRouteTests {
    @Test("ui06_recording_hud_route")
    func ui06_recording_hud_route() throws {
        let model = RecordingHudModel(mode: .recording)

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "06-recording-hud" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 7)
        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == false)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == false)
        #expect(Route.recordingHud.isPanelRoute == false)
    }

    @Test("renders the discard-confirm state without claiming live stop or discard behaviour")
    func discardConfirmState() async throws {
        let model = RecordingHudModel(mode: .discardConfirm)

        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == true)
        await model.handle("confirm-discard")
        #expect(model.mode == .discardConfirm)
        #expect(model.controls.map(\.testID).contains("recording-timer"))
        let path = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift"
        let source = try RepoPaths.text(at: path)
        for token in ["Timer", "Task.sleep", "recording.status", "UDSClient", "client.admin"] {
            #expect(!source.contains(token))
        }
    }
}
