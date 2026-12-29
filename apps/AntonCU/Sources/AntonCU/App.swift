//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import OSLog
import ShellKit
import SwiftUI

private let logger = Logger(
    subsystem: Bundle.main.bundleIdentifier ?? "io.github.mbuckaway.anton-cu",
    category: "launch-agent"
)

@main
struct AntonCUApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        Settings {
            EmptyView()
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let presenter: PanelPresenter
    private let launchRegistrar: AgentLaunchRegistrar
    private(set) var launchAgentStatus: AgentRegistrationStatus?
    private var statusItemController: StatusItemController?
    private var panelHost: PanelHostController?
    private var onboardingController: OnboardingWindowController?
    private var previewController: PreviewWindowController?
    private var hudWindow: RecordingHudWindow?

    override init() {
        presenter = PanelPresenter(client: UDSClient(configuration: .applicationDefault))
        launchRegistrar = AgentLaunchRegistrar()
        super.init()
    }

    func applicationDidFinishLaunching(_: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
        let launchStatus = launchRegistrar.registerOnLaunch()
        launchAgentStatus = launchStatus
        presenter.setLaunchAgentStatus(launchStatus)
        if let message = AgentLaunchNotice.message(for: launchStatus) {
            let outcome = String(describing: launchStatus)
            logger.error("Launch agent \(outcome, privacy: .public): \(message, privacy: .public)")
        }
        let status = StatusItemController()
        statusItemController = status
        panelHost = PanelHostController(presenter: presenter, statusItem: status.statusItem)
        status.onClick = { [weak self] in self?.panelHost?.toggle() }
        presenter.onMenuBarIconChanged = { [weak status] icon in
            status?.setIcon(icon)
        }
        onboardingController = OnboardingWindowController(presenter: presenter)
        previewController = PreviewWindowController(presenter: presenter)
        let window = RecordingHudWindow(model: presenter.hud)
        hudWindow = window
        window.updateVisibility(isLive: presenter.hud.isLive)
        Task { await presenter.start() }
        Task { await presenter.hud.refreshStatus() }
        if ProcessInfo.processInfo.environment["ANTON_CU_UI_PREVIEW"] == "1" {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.panelHost?.openDashboard()
            }
        }
    }
}
