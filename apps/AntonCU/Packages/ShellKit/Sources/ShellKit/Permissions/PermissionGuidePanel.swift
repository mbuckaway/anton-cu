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

    public init(presenter: PanelPresenter) {
        self.presenter = presenter
        let size = CGSize(width: Size.onboardingCardWidth, height: 320)
        panel = GuidePanel(size: size)
        hosting = NSHostingView(rootView: PermissionGuideView(model: presenter.guide) { [weak presenter] testID in
            await presenter?.handleGuideAction(testID)
        })
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.contentView = hosting
        panel.applyRoundedMask()
        tracker = SettingsWindowTracker()
        presenter.onGuideVisibilityChanged = { [weak self] visible in
            self?.setVisible(visible)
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

    private func show() {
        hosting.layoutSubtreeIfNeeded()
        let fitting = hosting.fittingSize
        let size = CGSize(
            width: max(fitting.width, Size.onboardingCardWidth),
            height: max(fitting.height, PermissionGuidePanelStyle.minimumHeight)
        )
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.setContentSize(size)
        panel.orderFrontRegardless()
        tracker.start(
            panelSize: { [weak panel] in panel?.frame.size ?? size },
            reposition: { [weak panel] frame in panel?.setFrameOrigin(frame.origin) }
        )
    }
}
