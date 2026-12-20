//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum PreviewState: String, Equatable, Sendable {
    case waiting, live, unavailable
}

@MainActor
@Observable
final class PreviewModel {
    private let client: UDSClient
    private(set) var state: PreviewState = .waiting
    private(set) var frameData: Data?
    private(set) var pausedFrameData: Data?
    var isPausedVisible = true

    init(client: UDSClient) {
        self.client = client
    }

    func panelDidOpen() async {
        await fetchPreview(paused: false)
    }

    func close() async {
        clearFrames()
        state = .waiting
        await client.close()
    }

    func retry() async {
        await fetchPreview(paused: false)
    }

    func retryPaused() async {
        await fetchPreview(paused: true)
    }

    private func clearFrames() {
        frameData = nil
        pausedFrameData = nil
    }

    func handle(_ testID: String) async {
        switch testID {
        case "preview-retry": await retry()
        case "preview-retry-paused": await retryPaused()
        case "preview-close": await close()
        default: break
        }
    }

    private func fetchPreview(paused: Bool) async {
        do {
            let reply = try await client.admin(op: "preview.get", args: nil)
            apply(reply.value, paused: paused)
        } catch {
            clearFrames()
            state = .unavailable
        }
    }

    private func apply(_ value: JSONValue?, paused: Bool) {
        guard let value, let raw = value["state"]?.string, let next = PreviewState(rawValue: raw) else {
            clearFrames()
            state = .unavailable
            return
        }
        if next == .live, let encoded = value["frame_base64"]?.string, let decoded = Data(base64Encoded: encoded) {
            if paused {
                pausedFrameData = decoded
            } else {
                frameData = decoded
                state = .live
            }
            return
        }
        clearFrames()
        state = next == .waiting ? .waiting : .unavailable
    }

    var texts: [TextSpec] {
        ["preview.state.a11y", "preview.waiting", "preview.unavailable", "preview.paused.body",
         "preview.card.title", "preview.card.body"].map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.operationPreview
        return [
            ctl(r, "preview-window", "group", "panel", "preview.window"),
            ctl(r, "preview-close", "button", "icon-button", "preview.close"),
            ctl(r, "preview-state-waiting", "status", "segment", "preview.state.waiting", on: state == .waiting),
            ctl(r, "preview-state-live", "status", "segment", "preview.state.live", on: state == .live),
            ctl(r, "preview-state-unavailable", "status", "segment", "preview.state.unavailable",
                on: state == .unavailable),
            ctl(r, "preview-retry", "button", "button", "preview.retry", vis: state == .unavailable),
            ctl(r, "preview-retry-paused", "button", "button", "preview.retry-paused", vis: isPausedVisible),
            ctl(r, "preview-paused", "group", "panel", "preview.paused", vis: isPausedVisible),
        ]
    }
}

struct PreviewWindow: View {
    let model: PreviewModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await model.handle(testID)
        }
        .frame(width: Route.operationPreview.width, height: Route.operationPreview.height, alignment: .topLeading)
    }
}
