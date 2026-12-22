//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import ShellKit
import SwiftUI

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
    private var hudWindow: RecordingHudWindow?

    override init() {
        presenter = PanelPresenter(client: UDSClient(configuration: .applicationDefault))
        launchRegistrar = AgentLaunchRegistrar()
        super.init()
    }

    func applicationDidFinishLaunching(_: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
        _ = launchRegistrar.registerOnLaunch()
        let window = RecordingHudWindow(model: presenter.hud)
        hudWindow = window
        window.updateVisibility(isLive: presenter.hud.isLive)
        Task { await presenter.start() }
        Task { await presenter.hud.refreshStatus() }
    }
}
