//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import CoreGraphics
import Foundation
import ShellKit
import SwiftUI

enum RecordingHudWindowStyle {
    static let styleMask: NSWindow.StyleMask = [.borderless, .nonactivatingPanel]
    static let isFloatingPanel = true
    static let level: NSWindow.Level = .statusBar
    static let collectionBehavior: NSWindow.CollectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    static let hidesOnDeactivate = false
    static let isReleasedWhenClosed = false
    static let animationBehavior: NSWindow.AnimationBehavior = .utilityWindow
    static let anchorOffset: CGFloat = 54
    static let edgeInset: CGFloat = 8
    static let nudgeStep: CGFloat = 8
    static let fineNudgeStep: CGFloat = 1
}

enum RecordingHudDirection: Equatable, Sendable {
    case left, right, up, down

    init?(keyCode: UInt16) {
        switch keyCode {
        case 123: self = .left
        case 124: self = .right
        case 125: self = .down
        case 126: self = .up
        default: return nil
        }
    }
}

enum RecordingHudKeyCommand: Equatable, Sendable {
    case cancelDiscard
    case nudge(RecordingHudDirection, shift: Bool)

    init?(keyCode: UInt16, shift: Bool, isDiscardConfirmOpen: Bool) {
        if isDiscardConfirmOpen {
            switch keyCode {
            case 53, 36, 76:
                self = .cancelDiscard
                return
            default:
                break
            }
        }
        guard let direction = RecordingHudDirection(keyCode: keyCode) else { return nil }
        self = .nudge(direction, shift: shift)
    }
}

enum RecordingHudGeometry {
    static func anchor(in visibleFrame: CGRect) -> CGRect {
        let size = CGSize(width: Route.recordingHud.width, height: Route.recordingHud.height)
        let origin = CGPoint(
            x: visibleFrame.midX - size.width / 2,
            y: visibleFrame.minY + RecordingHudWindowStyle.anchorOffset
        )
        return clamped(CGRect(origin: origin, size: size), in: visibleFrame)
    }

    static func nudged(
        _ frame: CGRect, direction: RecordingHudDirection, shift: Bool, in visibleFrame: CGRect
    ) -> CGRect {
        let step = shift ? RecordingHudWindowStyle.fineNudgeStep : RecordingHudWindowStyle.nudgeStep
        let delta = switch direction {
        case .left: CGSize(width: -step, height: 0)
        case .right: CGSize(width: step, height: 0)
        case .up: CGSize(width: 0, height: step)
        case .down: CGSize(width: 0, height: -step)
        }
        return clamped(frame.offsetBy(dx: delta.width, dy: delta.height), in: visibleFrame)
    }

    static func clamped(_ frame: CGRect, in visibleFrame: CGRect) -> CGRect {
        let inset = RecordingHudWindowStyle.edgeInset
        let minX = visibleFrame.minX + inset
        let maxX = max(minX, visibleFrame.maxX - inset - frame.width)
        let minY = visibleFrame.minY + inset
        let maxY = max(minY, visibleFrame.maxY - inset - frame.height)
        let x = min(max(frame.minX, minX), maxX)
        let y = min(max(frame.minY, minY), maxY)
        return CGRect(x: x, y: y, width: frame.width, height: frame.height)
    }
}

@MainActor
final class RecordingHudWindow: NSPanel {
    // The HUD origin persists in the shell's UserDefaults under these two keys,
    // restored clamped to the visible frame on relaunch.
    static let originXKey = "recordingHud.origin.x"
    static let originYKey = "recordingHud.origin.y"

    private let model: RecordingHudModel
    private let visibleFrameProvider: () -> CGRect
    private let defaults: UserDefaults
    private var gripDragOrigin: CGPoint?

    override var canBecomeKey: Bool {
        true
    }

    override var canBecomeMain: Bool {
        false
    }

    init(
        model: RecordingHudModel,
        visibleFrame: @escaping () -> CGRect = { NSScreen.main?.visibleFrame ?? .zero },
        defaults: UserDefaults = .standard
    ) {
        self.model = model
        visibleFrameProvider = visibleFrame
        self.defaults = defaults
        let frame = Self.initialFrame(in: visibleFrame(), defaults: defaults)
        super.init(
            contentRect: frame,
            styleMask: RecordingHudWindowStyle.styleMask,
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = RecordingHudWindowStyle.isFloatingPanel
        level = RecordingHudWindowStyle.level
        collectionBehavior = RecordingHudWindowStyle.collectionBehavior
        hidesOnDeactivate = RecordingHudWindowStyle.hidesOnDeactivate
        isReleasedWhenClosed = RecordingHudWindowStyle.isReleasedWhenClosed
        animationBehavior = RecordingHudWindowStyle.animationBehavior
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        becomesKeyOnlyIfNeeded = true
        let hosting = NSHostingView(rootView: RecordingHudView(
            model: model,
            onGripDrag: { [weak self] translation in self?.dragGrip(to: translation) },
            onGripDragEnded: { [weak self] in self?.endGripDrag() }
        ))
        hosting.frame = NSRect(origin: .zero, size: frame.size)
        hosting.autoresizingMask = [.width, .height]
        contentView = hosting
        model.onLiveChanged = { [weak self] live in self?.updateVisibility(isLive: live) }
        model.onModeChanged = { [weak self] _ in self?.fitContent() }
        setFrame(frame, display: false)
    }

    private static func initialFrame(in visibleFrame: CGRect, defaults: UserDefaults) -> CGRect {
        let anchor = RecordingHudGeometry.anchor(in: visibleFrame)
        guard
            let savedX = defaults.object(forKey: originXKey) as? NSNumber,
            let savedY = defaults.object(forKey: originYKey) as? NSNumber
        else {
            return anchor
        }
        let saved = CGRect(
            x: CGFloat(savedX.doubleValue),
            y: CGFloat(savedY.doubleValue),
            width: anchor.width,
            height: anchor.height
        )
        return RecordingHudGeometry.clamped(saved, in: visibleFrame)
    }

    private func persistOrigin() {
        let origin = frame.origin
        defaults.set(Double(origin.x), forKey: Self.originXKey)
        defaults.set(Double(origin.y), forKey: Self.originYKey)
    }

    func updateVisibility(isLive: Bool) {
        if isLive {
            if !isVisible {
                orderFrontRegardless()
            }
        } else if isVisible {
            orderOut(nil)
        }
    }

    func nudge(_ direction: RecordingHudDirection, shift: Bool) {
        let next = RecordingHudGeometry.nudged(
            frame, direction: direction, shift: shift, in: visibleFrameProvider()
        )
        setFrame(next, display: true)
        persistOrigin()
    }

    func dragGrip(to translation: CGSize) {
        if gripDragOrigin == nil {
            gripDragOrigin = frame.origin
        }
        guard let origin = gripDragOrigin else { return }
        let proposed = CGRect(
            x: origin.x + translation.width,
            y: origin.y - translation.height,
            width: frame.width,
            height: frame.height
        )
        setFrame(RecordingHudGeometry.clamped(proposed, in: visibleFrameProvider()), display: true)
        persistOrigin()
    }

    func endGripDrag() {
        gripDragOrigin = nil
    }

    override func keyDown(with event: NSEvent) {
        let command = RecordingHudKeyCommand(
            keyCode: event.keyCode,
            shift: event.modifierFlags.contains(.shift),
            isDiscardConfirmOpen: model.isDiscardConfirmOpen
        )
        switch command {
        case .cancelDiscard:
            Task { [weak self] in
                await self?.model.handle("cancel-discard")
            }
        case let .nudge(direction, shift):
            nudge(direction, shift: shift)
        case nil:
            super.keyDown(with: event)
        }
    }

    private func fitContent() {
        guard let hosting = contentView as? NSHostingView<RecordingHudView> else { return }
        hosting.layoutSubtreeIfNeeded()
        let ideal = hosting.fittingSize
        guard ideal.width > 0, ideal.height > 0 else { return }
        let size = CGSize(
            width: max(ideal.width, Route.recordingHud.width),
            height: max(ideal.height, Route.recordingHud.height)
        )
        let next = CGRect(
            x: frame.midX - size.width / 2,
            y: frame.minY,
            width: size.width,
            height: size.height
        )
        setFrame(RecordingHudGeometry.clamped(next, in: visibleFrameProvider()), display: true)
        persistOrigin()
    }
}
