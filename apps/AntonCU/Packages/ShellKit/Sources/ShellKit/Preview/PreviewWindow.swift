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
    let refreshInterval: Duration
    let refreshSleep: @Sendable (Duration) async throws -> Void
    var refreshTask: Task<Void, Never>?
    private(set) var isVisible = false
    private(set) var state: PreviewState = .waiting
    private(set) var frameData: Data?
    private(set) var pausedFrameData: Data?
    var isPausedVisible = true

    init(
        client: UDSClient,
        refreshInterval: Duration = .seconds(1),
        refreshSleep: @escaping @Sendable (Duration) async throws -> Void = defaultRefreshSleep
    ) {
        self.client = client
        self.refreshInterval = refreshInterval
        self.refreshSleep = refreshSleep
    }

    func panelDidOpen() async {
        isVisible = true
        cancelRefreshLoop()
        await fetchPrimary()
        restartRefreshIfNeeded()
    }

    func panelDidHide() {
        isVisible = false
        cancelRefreshLoop()
        frameData = nil
        pausedFrameData = nil
        state = .waiting
    }

    func retry() async {
        guard isVisible else { return }
        cancelRefreshLoop()
        await fetchPrimary()
        restartRefreshIfNeeded()
    }

    func retryPaused() async {
        guard isVisible else { return }
        await fetchPaused()
    }

    func handle(_ testID: String) async {
        switch testID {
        case "preview-retry": await retry()
        case "preview-retry-paused": await retryPaused()
        case "preview-close": panelDidHide()
        default: break
        }
    }

    private func restartRefreshIfNeeded() {
        if isVisible, state != .unavailable {
            startRefreshLoop()
        }
    }

    func fetchPrimary() async {
        do {
            let reply = try await client.admin(op: "preview.get", args: nil)
            applyPrimary(reply.value)
        } catch {
            frameData = nil
            state = .unavailable
        }
    }

    private func fetchPaused() async {
        do {
            let reply = try await client.admin(op: "preview.get", args: nil)
            applyPaused(reply.value)
        } catch {
            pausedFrameData = nil
        }
    }

    private func applyPrimary(_ value: JSONValue?) {
        guard let value, let raw = value["state"]?.string, let next = PreviewState(rawValue: raw) else {
            frameData = nil
            state = .unavailable
            return
        }
        let decoded = next == .live ? value["frame_base64"]?.string.flatMap { Data(base64Encoded: $0) } : nil
        frameData = decoded
        state = decoded != nil ? .live : (next == .waiting ? .waiting : .unavailable)
    }

    private func applyPaused(_ value: JSONValue?) {
        guard let value, value["state"]?.string == PreviewState.live.rawValue,
              let encoded = value["frame_base64"]?.string, let decoded = Data(base64Encoded: encoded)
        else {
            pausedFrameData = nil
            return
        }
        pausedFrameData = decoded
    }

    var texts: [TextSpec] {
        specs("""
        preview.state.a11y preview.waiting preview.unavailable preview.paused.body preview.card.title
        preview.card.body
        """)
    }

    var controls: [ControlSpec] {
        let route = Route.operationPreview
        return [
            ctl(route, "preview-window", "group", "panel", "preview.window"),
            ctl(route, "preview-close", "button", "icon-button", "preview.close"),
            ctl(route, "preview-state-waiting", "status", "segment", "preview.state.waiting", on: state == .waiting),
            ctl(route, "preview-state-live", "status", "segment", "preview.state.live", on: state == .live),
            ctl(route, "preview-state-unavailable", "status", "segment", "preview.state.unavailable",
                on: state == .unavailable),
            ctl(route, "preview-retry", "button", "button", "preview.retry", vis: state == .unavailable),
            ctl(route, "preview-retry-paused", "button", "button", "preview.retry-paused", vis: isPausedVisible),
            ctl(route, "preview-paused", "group", "panel", "preview.paused", vis: isPausedVisible),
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
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }
}
