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
        MenuBarExtra {
            PanelContentView(presenter: appDelegate.presenter)
                .task { await appDelegate.presenter.hud.refreshStatus() }
        } label: {
            StatusItemLabel()
        }
        .menuBarExtraStyle(.window)
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let presenter: PanelPresenter
    private let launchRegistrar: AgentLaunchRegistrar
    private(set) var launchAgentStatus: AgentRegistrationStatus = .registered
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
        if let message = AgentLaunchNotice.message(for: launchStatus) {
            let outcome = String(describing: launchStatus)
            logger.error("Launch agent \(outcome, privacy: .public): \(message, privacy: .public)")
            AccessibilityAnnouncement.post(message)
        }
        let window = RecordingHudWindow(model: presenter.hud)
        hudWindow = window
        window.updateVisibility(isLive: presenter.hud.isLive)
        Task { await presenter.start() }
        Task { await presenter.hud.refreshStatus() }
    }
}
