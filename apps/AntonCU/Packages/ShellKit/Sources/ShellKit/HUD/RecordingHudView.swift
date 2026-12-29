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
                .fill(Color.recordingRed)
                .frame(width: Layout.dotSize, height: Layout.dotSize)
                .accessibilityHidden(true)
            timer
            CopyText(key: "recording.hud")
                .font(.subheadline)
                .foregroundStyle(Color.previewText.opacity(0.66))
                .lineLimit(1)
            stopButton
            discardButton
        }
        .foregroundStyle(Color.previewText)
        .padding(.leading, Layout.leadingPadding)
        .padding(.trailing, Layout.trailingPadding)
        .padding(.vertical, Layout.verticalPadding)
        .frame(width: Layout.pillWidth, height: Layout.pillHeight)
        .background(Color.hudScrim, in: Capsule())
        .shadow(color: Color.shadowHud, radius: Shadow.hudRadius, y: Shadow.hudY)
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
            .font(.antonHudTimer)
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
                .background(Color.recordingRed, in: Circle())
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
                .background(Color.previewText.opacity(0.12), in: Circle())
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focused($focusedControl, equals: "discard-recording")
        .accessibilityLabel(Text("recording.discard"))
        .accessibilityIdentifier(Route.recordingHud.identifier("discard-recording"))
    }

    private var discardCard: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            CopyText(key: "state.recording.discard-confirm")
                .font(.antonDialogTitle)
                .foregroundStyle(Color.antText)
            CopyText(key: "recording.discard-confirm.body")
                .font(.antonRowSub)
                .foregroundStyle(Color.antSecondaryText)
            HStack(spacing: Size.dialogFooterGap) {
                Spacer()
                Button {
                    Task { await model.handle("cancel-discard") }
                } label: {
                    CopyText(key: "recording.cancel-discard")
                }
                .buttonStyle(DesignButtonStyle(variant: .default, small: true, block: false))
                .focused($focusedControl, equals: RecordingHudFocus.cancelDiscard)
                .accessibilityIdentifier(Route.recordingHud.identifier("cancel-discard"))
                Button(role: .destructive) {
                    Task { await model.handle("confirm-discard") }
                } label: {
                    CopyText(key: "recording.confirm-discard")
                }
                .buttonStyle(DesignButtonStyle(variant: .danger, small: true, block: false))
                .focused($focusedControl, equals: RecordingHudFocus.confirmDiscard)
                .accessibilityHint(Text("recording.discard-confirm.body"))
                .accessibilityIdentifier(Route.recordingHud.identifier("confirm-discard"))
            }
        }
        .padding(Inset.cardBody)
        .frame(width: Layout.discardWidth, alignment: .leading)
        .background(Color.surface)
        .clipShape(RoundedRectangle(cornerRadius: Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: Radius.md, style: .continuous)
                .strokeBorder(Color.antSeparator, lineWidth: Size.cardBorder)
        }
        .accessibilityElement(children: .contain)
    }
}
