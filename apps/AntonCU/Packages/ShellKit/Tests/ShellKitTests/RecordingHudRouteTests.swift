//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct RecordingHudRouteTests {
    private func dummyClient() -> UDSClient {
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/antoncu-hud-absent.sock",
            tokenPath: "/tmp/antoncu-hud-absent.token"
        )
        return UDSClient(configuration: configuration)
    }

    @Test("ui06_recording_hud_route")
    func ui06_recording_hud_route() throws {
        let model = RecordingHudModel(client: dummyClient())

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

    @Test("opens the discard confirmation and returns without a wire call")
    func discardConfirmState() async {
        let model = RecordingHudModel(client: dummyClient())

        await model.handle("discard-recording")
        #expect(model.mode == .discardConfirm)
        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == true)
        #expect(model.controls.map(\.testID).contains("recording-timer"))

        await model.handle("cancel-discard")
        #expect(model.mode == .recording)
        #expect(model.controls.first { $0.testID == "cancel-discard" }?.isVisible == false)
        #expect(model.controls.first { $0.testID == "confirm-discard" }?.isVisible == false)
        #expect(model.statusError == nil)
        #expect(model.elapsedText == "00:00")
    }
}
