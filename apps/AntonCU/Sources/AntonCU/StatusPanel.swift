//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

final class StatusPanel: NSPanel {
    override var canBecomeKey: Bool {
        true
    }

    override var canBecomeMain: Bool {
        false
    }
}

/// Hosts the status card in a non-activating floating panel.
@MainActor
final class StatusPanelController: NSObject, NSWindowDelegate {
    private let model: StatusModel
    private let panel: StatusPanel
    private var refreshTask: Task<Void, Never>?

    init(model: StatusModel) {
        self.model = model
        panel = StatusPanel(
            contentRect: NSRect(
                x: 0,
                y: 0,
                width: StatusPanelLayout.cardWidth,
                height: StatusPanelLayout.cardHeight
            ),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        super.init()
        configurePanel()
        panel.contentView = NSHostingView(rootView: StatusCardView(model: model))
    }

    func show() {
        position()
        panel.orderFrontRegardless()
        refresh()
    }

    func hide() {
        panel.orderOut(nil)
        refreshTask?.cancel()
        Task { await model.close() }
    }

    func windowDidResignKey(_: Notification) {
        hide()
    }

    private func configurePanel() {
        panel.isFloatingPanel = true
        panel.level = .statusBar
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.animationBehavior = .utilityWindow
        panel.backgroundColor = .clear
        panel.isOpaque = false
        panel.hasShadow = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.delegate = self
    }

    private func position() {
        let screen = NSScreen.main ?? NSScreen.screens.first
        guard let visibleFrame = screen?.visibleFrame else { return }
        panel.setFrame(StatusPanelLayout.frame(visibleFrame: visibleFrame), display: false)
    }

    private func refresh() {
        refreshTask?.cancel()
        refreshTask = Task { await model.refresh() }
    }
}
