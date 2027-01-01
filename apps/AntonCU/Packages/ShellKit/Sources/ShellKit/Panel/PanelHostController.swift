//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

@MainActor
public final class PanelHostController: NSObject, NSWindowDelegate {
    private let presenter: PanelPresenter
    private let statusItem: NSStatusItem
    let window: PanelWindow
    private let hosting: NSHostingView<PanelContentView>
    private var screenObserver: NSObjectProtocol?
    private var suppressResignKey = false

    public init(presenter: PanelPresenter, statusItem: NSStatusItem) {
        self.presenter = presenter
        self.statusItem = statusItem
        window = PanelWindow(route: .dashboard)
        hosting = NSHostingView(rootView: PanelContentView(presenter: presenter))
        super.init()
        hosting.autoresizingMask = [.width, .height]
        window.contentView = hosting
        window.delegate = self
        window.onDismiss = { [weak self] in self?.presenter.hide() }
        window.onCloseWindow = { [weak self] in self?.presenter.hide() }
        window.onSettings = { [weak self] in self?.openSettings() }
        presenter.onPanelVisibilityChanged = { [weak self] visible in
            if visible {
                self?.showWindow()
            } else {
                self?.window.orderOut(nil)
            }
        }
        presenter.onRouteChanged = { [weak self] route in
            self?.routeChanged(route)
        }
        screenObserver = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.window.isVisible else { return }
                self.routeChanged(self.presenter.currentRoute)
            }
        }
    }

    public func toggle() {
        suppressResignKey = true
        presenter.toggle()
        suppressResignKey = false
    }

    public func openDashboard() {
        presenter.show(.dashboard)
    }

    public func open(routeSlug: String) {
        guard let route = Route(rawValue: routeSlug), route.isPanelRoute else { return }
        presenter.show(route)
    }

    public func openOnboarding() async {
        await presenter.raiseOnboarding(from: presenter.currentRoute)
    }

    public func openPermissionGuide() async {
        await presenter.showPermissionGuideForVerification(from: presenter.currentRoute)
    }

    private func openSettings() {
        if presenter.isPanelVisible {
            presenter.push(.settingsUpdates)
        } else {
            presenter.show(.dashboard)
            presenter.push(.settingsUpdates)
        }
    }

    private func showWindow() {
        let route = presenter.currentRoute
        resize(to: route)
        anchor(route: route)
        window.orderFrontRegardless()
        window.makeKey()
    }

    private func routeChanged(_ route: Route) {
        guard window.isVisible || presenter.isPanelVisible else { return }
        resize(to: route)
        anchor(route: route)
    }

    private func resize(to route: Route) {
        let size = CGSize(width: route.width, height: route.height)
        hosting.frame = NSRect(origin: .zero, size: size)
        window.setContentSize(size)
    }

    private func anchor(route: Route) {
        let screen = statusItem.button?.window?.screen ?? NSScreen.main ?? NSScreen.screens.first
        guard let visibleFrame = screen?.visibleFrame else { return }
        let itemTrailing = statusItem.button?.window?.frame.maxX ?? 0
        let trailing = itemTrailing > visibleFrame.minX ? itemTrailing : visibleFrame.maxX
        window.anchor(on: visibleFrame, statusItemTrailingEdge: trailing, route: route)
        hosting.frame = NSRect(origin: .zero, size: window.contentRect(forFrameRect: window.frame).size)
    }

    public func windowDidResignKey(_: Notification) {
        guard !suppressResignKey else { return }
        if presenter.isPanelVisible, window.isVisible {
            presenter.hide()
        }
    }
}

@MainActor
final class FloatingPanel: NSPanel {
    override var canBecomeKey: Bool {
        true
    }

    override var canBecomeMain: Bool {
        false
    }

    init(size: CGSize) {
        super.init(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = true
        level = .statusBar
        collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        animationBehavior = .utilityWindow
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        becomesKeyOnlyIfNeeded = true
    }
}

@MainActor
public final class OnboardingWindowController {
    private let presenter: PanelPresenter
    let panel: FloatingPanel
    private let hosting: NSHostingView<OnboardingCard>

    public init(presenter: PanelPresenter) {
        self.presenter = presenter
        let size = CGSize(width: Size.onboardingCardWidth, height: 367)
        panel = FloatingPanel(size: size)
        hosting = NSHostingView(
            rootView: OnboardingCard(model: presenter.onboarding) { [weak presenter] testID in
                await presenter?.handleOnboardingAction(testID)
            }
        )
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.contentView = hosting
        presenter.onOnboardingVisibilityChanged = { [weak self] visible in
            self?.setVisible(visible)
        }
        if presenter.isOnboardingVisible {
            setVisible(true)
        }
    }

    private func setVisible(_ visible: Bool) {
        if visible {
            Task { [weak presenter] in
                await presenter?.onboarding.panelDidOpen()
            }
            hosting.layoutSubtreeIfNeeded()
            let fitting = hosting.fittingSize
            let size = CGSize(
                width: max(fitting.width, Size.onboardingCardWidth),
                height: max(fitting.height, 367)
            )
            hosting.frame = NSRect(origin: .zero, size: size)
            panel.setContentSize(size)
            let screen = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame
                ?? NSRect(x: 0, y: 0, width: size.width, height: size.height)
            let x = min(
                max(screen.minX + Size.visibleFrameMargin, screen.midX - size.width / 2),
                screen.maxX - size.width - Size.visibleFrameMargin
            )
            let y = max(screen.minY + Size.visibleFrameMargin, screen.maxY - size.height - Size.visibleFrameMargin)
            panel.setFrameOrigin(NSPoint(x: x, y: y))
            panel.orderFrontRegardless()
        } else {
            panel.orderOut(nil)
        }
    }
}

@MainActor
public final class PreviewWindowController {
    private let presenter: PanelPresenter
    let panel: FloatingPanel
    private let hosting: NSHostingView<PreviewWindow>

    public init(presenter: PanelPresenter) {
        self.presenter = presenter
        let size = CGSize(width: Route.operationPreview.width, height: Route.operationPreview.height)
        panel = FloatingPanel(size: size)
        hosting = NSHostingView(rootView: PreviewWindow(model: presenter.preview))
        hosting.frame = NSRect(origin: .zero, size: size)
        panel.contentView = hosting
    }

    public func show() {
        hosting.layoutSubtreeIfNeeded()
        let size = hosting.fittingSize
        let screen = (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame
            ?? NSRect(x: 0, y: 0, width: size.width, height: size.height)
        let x = min(
            max(screen.minX + Size.previewRight, screen.maxX - size.width - Size.previewRight),
            screen.maxX - size.width - Size.visibleFrameMargin
        )
        let y = max(screen.minY + Size.visibleFrameMargin, screen.maxY - size.height - Size.previewTop)
        panel.setFrame(NSRect(x: x, y: y, width: size.width, height: size.height), display: true)
        panel.orderFrontRegardless()
    }

    public func hide() {
        panel.orderOut(nil)
    }
}
