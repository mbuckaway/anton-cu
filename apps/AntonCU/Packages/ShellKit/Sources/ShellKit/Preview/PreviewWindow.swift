//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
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
        VStack(spacing: Size.previewStackGap) {
            primaryPreview
            if model.isPausedVisible {
                pausedPreview
            }
        }
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var primaryPreview: some View {
        let root = controls.spec("preview-window")
        let close = controls.spec("preview-close")
        return VStack(spacing: 0) {
            toolbar(title: String(format: LocalizedCopy.rawValue(for: root.copyKey), "Example")) {
                SpecIconButton(spec: close, icon: .x, iconSize: Size.inlineIcon) {
                    Task { await model.handle(close.testID) }
                }
            }
            stateRow
            canvas
        }
        .frame(width: Route.operationPreview.width)
        .background(Color.surface)
        .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.md, style: .continuous)
                .strokeBorder(Color.glassBorder, lineWidth: Size.hairline)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(root.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(root.copyKey)))
    }

    private func toolbar<Trailing: View>(title: String, @ViewBuilder trailing: () -> Trailing) -> some View {
        HStack(spacing: Size.previewToolbarGap) {
            AppSquareMark(letter: "S")
            Text(verbatim: title)
                .font(.antonRowSub)
                .foregroundStyle(Color.previewText)
                .lineLimit(1)
                .truncationMode(.tail)
                .frame(maxWidth: .infinity, alignment: .leading)
            trailing()
        }
        .padding(Inset.previewToolbar)
        .background(Color.previewChrome)
    }

    private var stateRow: some View {
        let specs = [
            controls.spec("preview-state-waiting"),
            controls.spec("preview-state-live"),
            controls.spec("preview-state-unavailable"),
        ]
        return SegmentGroup {
            ForEach(specs, id: \.testID) { spec in
                SegmentItem(spec: spec, isSelected: spec.isOn == true)
            }
        }
        .padding(.horizontal, Space.sm)
        .padding(.vertical, Space.xs)
        .overlay(alignment: .bottom) {
            Rectangle().fill(Color.antSeparator).frame(height: Size.hairline)
        }
    }

    private var canvas: some View {
        ZStack {
            Color.previewCanvas
            switch model.state {
            case .waiting:
                CopyText(key: "preview.waiting")
                    .font(.antonRowSub)
                    .foregroundStyle(Color.previewText.opacity(0.65))
            case .live:
                if let data = model.frameData, let image = NSImage(data: data) {
                    Image(nsImage: image)
                        .resizable()
                        .scaledToFit()
                } else {
                    CopyText(key: "preview.waiting")
                        .font(.antonRowSub)
                        .foregroundStyle(Color.previewText.opacity(0.65))
                }
            case .unavailable:
                VStack(spacing: Space.sm) {
                    CopyText(key: "preview.unavailable")
                        .font(.antonRowSub)
                        .foregroundStyle(Color.previewText.opacity(0.65))
                    SpecButton(spec: controls.spec("preview-retry"), small: true, icon: .refresh) {
                        Task { await model.handle("preview-retry") }
                    }
                }
            }
        }
        .aspectRatio(Size.previewAspect, contentMode: .fit)
    }

    private var pausedPreview: some View {
        let root = controls.spec("preview-paused")
        let retry = controls.spec("preview-retry-paused")
        return VStack(spacing: 0) {
            HStack(spacing: Size.previewToolbarGap) {
                AppSquareMark(letter: "S")
                Text(verbatim: String(format: LocalizedCopy.rawValue(for: root.copyKey), "Paused"))
                    .font(.antonRowSub)
                    .foregroundStyle(Color.previewText)
                    .lineLimit(1)
                Spacer(minLength: 0)
                CopyText(key: "preview.paused")
                    .font(.caption2)
                    .foregroundStyle(Color.previewText.opacity(0.65))
            }
            .padding(Inset.previewToolbar)
            .background(Color.previewChrome)
            ZStack {
                Color.previewCanvas
                VStack(spacing: Space.sm) {
                    CopyText(key: "preview.paused.body")
                        .font(.antonRowSub)
                        .foregroundStyle(Color.previewText.opacity(0.65))
                    SpecButton(spec: retry, small: true, icon: .refresh) {
                        Task { await model.handle("preview-retry-paused") }
                    }
                }
            }
            .aspectRatio(Size.previewAspect, contentMode: .fit)
        }
        .frame(width: Size.previewPausedWidth)
        .background(Color.surface)
        .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.md, style: .continuous)
                .strokeBorder(Color.glassBorder, lineWidth: Size.hairline)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(root.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(root.copyKey)))
    }
}
