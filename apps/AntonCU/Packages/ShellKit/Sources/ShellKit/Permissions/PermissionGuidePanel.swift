//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

public enum PermissionGuidePanelStyle {
    public static let styleMask: NSWindow.StyleMask = [.borderless, .nonactivatingPanel]
    public static let level: NSWindow.Level = .modalPanel
    public static let collectionBehavior: NSWindow.CollectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    public static let cornerRadius: CGFloat = 20
    public static let isFloatingPanel = true
    public static let hidesOnDeactivate = false
    public static let isReleasedWhenClosed = false
    public static let isOpaque = false
    public static let hasShadow = true
    public static let canBecomeKey = true
    public static let canBecomeMain = false
    public static let becomesKeyOnlyIfNeeded = true
    public static let minimumHeight: CGFloat = 200
}

@MainActor
final class GuidePanel: NSPanel {
    override var canBecomeKey: Bool {
        PermissionGuidePanelStyle.canBecomeKey
    }

    override var canBecomeMain: Bool {
        PermissionGuidePanelStyle.canBecomeMain
    }

    init(size: CGSize) {
        super.init(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: PermissionGuidePanelStyle.styleMask,
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = PermissionGuidePanelStyle.isFloatingPanel
        level = PermissionGuidePanelStyle.level
        collectionBehavior = PermissionGuidePanelStyle.collectionBehavior
        hidesOnDeactivate = PermissionGuidePanelStyle.hidesOnDeactivate
        isReleasedWhenClosed = PermissionGuidePanelStyle.isReleasedWhenClosed
        animationBehavior = .utilityWindow
        backgroundColor = .clear
        isOpaque = PermissionGuidePanelStyle.isOpaque
        hasShadow = PermissionGuidePanelStyle.hasShadow
        becomesKeyOnlyIfNeeded = PermissionGuidePanelStyle.becomesKeyOnlyIfNeeded
    }

    func applyRoundedMask(cornerRadius: CGFloat = PermissionGuidePanelStyle.cornerRadius) {
        guard let contentView else { return }
        contentView.wantsLayer = true
        contentView.layer?.cornerRadius = cornerRadius
        contentView.layer?.masksToBounds = true
    }
}

@MainActor
public final class PermissionGuidePanelController {
    private let presenter: PanelPresenter
    let panel: GuidePanel
    private let hosting: NSHostingView<PermissionGuideView>
    private let tracker: SettingsWindowTracker
    private var screenObserver: NSObjectProtocol?

    public convenience init(presenter: PanelPresenter) {
        self.init(presenter: presenter, tracker: SettingsWindowTracker())
    }

    init(presenter: PanelPresenter, tracker: SettingsWindowTracker) {
        self.presenter = presenter
        let size = CGSize(width: Size.onboardingCardWidth, height: 320)
        panel = GuidePanel(size: size)
        hosting = NSHostingView(rootView: PermissionGuideView(model: presenter.guide) { [weak presenter] testID in
            await presenter?.handleGuideAction(testID)
        })
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.contentView = hosting
        panel.applyRoundedMask()
        self.tracker = tracker
        presenter.onGuideVisibilityChanged = { [weak self] visible in
            self?.setVisible(visible)
        }
        presenter.guide.onPhaseChanged = { [weak self] in
            self?.relayout()
        }
        screenObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.relayout()
            }
        }
        if presenter.isGuideVisible {
            setVisible(true)
        }
    }

    private func setVisible(_ visible: Bool) {
        if visible {
            show()
        } else {
            tracker.stop()
            panel.orderOut(nil)
        }
    }

    private func measuredSize() -> CGSize {
        hosting.layoutSubtreeIfNeeded()
        let fitting = hosting.fittingSize
        return CGSize(
            width: max(fitting.width, Size.onboardingCardWidth),
            height: max(fitting.height, PermissionGuidePanelStyle.minimumHeight)
        )
    }

    private func show() {
        let size = measuredSize()
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.setContentSize(size)
        let frame = tracker.dockFrame(panelSize: size)
        panel.setFrame(frame, display: false)
        panel.orderFrontRegardless()
        tracker.start(
            panelSize: { [weak panel] in panel?.frame.size ?? size },
            reposition: { [weak panel] frame in panel?.setFrameOrigin(frame.origin) }
        )
    }

    private func relayout() {
        guard panel.isVisible else { return }
        let size = measuredSize()
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.setContentSize(size)
        let frame = tracker.dockFrame(panelSize: size)
        panel.setFrame(frame, display: true)
    }
}
