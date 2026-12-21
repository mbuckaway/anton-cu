//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum RecordingHudFocus {
    static let discardRecording = "discard-recording"
    static let cancelDiscard = "cancel-discard"
    static let confirmDiscard = "confirm-discard"

    static func target(previous: RecordingHudMode?, current: RecordingHudMode) -> String? {
        switch current {
        case .discardConfirm:
            return cancelDiscard
        case .recording:
            return previous == .discardConfirm ? discardRecording : nil
        }
    }
}

public struct RecordingHudView: View {
    private enum Layout {
        static let pillWidth = Route.recordingHud.width
        static let pillHeight = Route.recordingHud.height
        static let discardWidth: CGFloat = 360
        static let discardGap: CGFloat = 24
        static let buttonSize: CGFloat = 28
        static let dotSize: CGFloat = 8
        static let spacing: CGFloat = 12
        static let leadingPadding: CGFloat = 13
        static let trailingPadding: CGFloat = 9
        static let verticalPadding: CGFloat = 7
        static let cardPadding: CGFloat = 12
        static let cardRadius: CGFloat = 12
    }

    let model: RecordingHudModel
    let onGripDrag: ((CGSize) -> Void)?
    let onGripDragEnded: (() -> Void)?
    @FocusState private var focusedControl: String?

    public init(
        model: RecordingHudModel,
        onGripDrag: ((CGSize) -> Void)? = nil,
        onGripDragEnded: (() -> Void)? = nil
    ) {
        self.model = model
        self.onGripDrag = onGripDrag
        self.onGripDragEnded = onGripDragEnded
    }

    public var body: some View {
        VStack(spacing: Layout.discardGap) {
            if model.mode == .discardConfirm {
                discardCard
            }
            pill
        }
        .fixedSize()
        .onAppear {
            focusedControl = RecordingHudFocus.target(previous: nil, current: model.mode)
        }
        .onChange(of: model.mode) { oldMode, newMode in
            focusedControl = RecordingHudFocus.target(previous: oldMode, current: newMode)
        }
    }

    private var pill: some View {
        HStack(spacing: Layout.spacing) {
            grip
            Circle()
                .fill(Color.red)
                .frame(width: Layout.dotSize, height: Layout.dotSize)
                .accessibilityHidden(true)
            timer
            Text("recording.hud")
                .font(.caption)
                .lineLimit(1)
            stopButton
            discardButton
        }
        .foregroundStyle(.white)
        .padding(.leading, Layout.leadingPadding)
        .padding(.trailing, Layout.trailingPadding)
        .padding(.vertical, Layout.verticalPadding)
        .frame(width: Layout.pillWidth, height: Layout.pillHeight)
        .background(Color.black.opacity(0.85), in: Capsule())
        .allowsHitTesting(model.pillState.isHitTestable)
        .disabled(!model.pillState.isFocusable)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text("recording.hud.a11y"))
        .accessibilityIdentifier(Route.recordingHud.identifier("recording-hud"))
        .accessibilityHidden(model.pillState.isAccessibilityHidden)
    }

    private var grip: some View {
        Image(systemName: "line.3.horizontal")
            .frame(width: Layout.buttonSize, height: Layout.buttonSize)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 1)
                    .onChanged { value in onGripDrag?(value.translation) }
                    .onEnded { _ in onGripDragEnded?() }
            )
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text("recording.grip"))
            .accessibilityAddTraits(.isButton)
            .accessibilityIdentifier(Route.recordingHud.identifier("hud-grip"))
    }

    private var timer: some View {
        Text(verbatim: model.elapsedText)
            .font(.system(size: 13, weight: .medium, design: .monospaced))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text("recording.timer.a11y"))
            .accessibilityValue(Text(verbatim: model.elapsedText))
            .accessibilityIdentifier(Route.recordingHud.identifier("recording-timer"))
    }

    private var stopButton: some View {
        Button {
            Task { await model.handle("stop-recording") }
        } label: {
            Image(systemName: "stop.fill")
                .frame(width: Layout.buttonSize, height: Layout.buttonSize)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text("recording.stop"))
        .accessibilityIdentifier(Route.recordingHud.identifier("stop-recording"))
    }

    private var discardButton: some View {
        Button {
            Task { await model.handle("discard-recording") }
        } label: {
            Image(systemName: "trash")
                .frame(width: Layout.buttonSize, height: Layout.buttonSize)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focused($focusedControl, equals: "discard-recording")
        .accessibilityLabel(Text("recording.discard"))
        .accessibilityIdentifier(Route.recordingHud.identifier("discard-recording"))
    }

    private var discardCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("state.recording.discard-confirm")
                .font(.headline)
            Text("recording.discard-confirm.body")
                .font(.caption)
            HStack(spacing: 8) {
                Spacer()
                Button {
                    Task { await model.handle("cancel-discard") }
                } label: {
                    Text("recording.cancel-discard")
                }
                .focused($focusedControl, equals: RecordingHudFocus.cancelDiscard)
                .accessibilityIdentifier(Route.recordingHud.identifier("cancel-discard"))
                Button(role: .destructive) {
                    Task { await model.handle("confirm-discard") }
                } label: {
                    Text("recording.confirm-discard")
                }
                .focused($focusedControl, equals: RecordingHudFocus.confirmDiscard)
                .accessibilityHint(Text("recording.discard-confirm.body"))
                .accessibilityIdentifier(Route.recordingHud.identifier("confirm-discard"))
            }
        }
        .padding(Layout.cardPadding)
        .frame(width: Layout.discardWidth, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: Layout.cardRadius)
                .fill(Color(nsColor: .windowBackgroundColor))
        )
        .accessibilityElement(children: .contain)
    }
}
