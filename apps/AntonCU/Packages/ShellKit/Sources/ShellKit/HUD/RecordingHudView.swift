//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum RecordingHudMode: String, Equatable, Sendable {
    case recording
    case discardConfirm = "discard-confirm"
}

@MainActor
@Observable
final class RecordingHudModel {
    private(set) var mode: RecordingHudMode

    init(mode: RecordingHudMode = .recording) {
        self.mode = mode
    }

    func handle(_: String) async {}

    var texts: [TextSpec] {
        ["recording.hud.a11y", "recording.consent.title", "recording.consent.body",
         "recording.consent.limit", "recording.consent.filters", "recording.discard-confirm.body"]
            .map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.recordingHud
        let confirming = mode == .discardConfirm
        return [
            ctl(r, "recording-hud", "group", "panel", "recording.hud"),
            ctl(r, "hud-grip", "button", "icon-button", "recording.grip"),
            ctl(r, "recording-timer", "status", "text", "recording.timer"),
            ctl(r, "stop-recording", "button", "icon-button", "recording.stop"),
            ctl(r, "discard-recording", "button", "icon-button", "recording.discard"),
            ctl(r, "cancel-discard", "button", "button", "recording.cancel-discard", vis: confirming),
            ctl(r, "confirm-discard", "button", "button", "recording.confirm-discard", vis: confirming),
        ]
    }
}

struct RecordingHudView: View {
    let model: RecordingHudModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await model.handle(testID)
        }
        .frame(width: Route.recordingHud.width, height: Route.recordingHud.height, alignment: .topLeading)
    }
}
