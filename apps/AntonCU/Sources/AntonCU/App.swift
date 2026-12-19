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
        } label: {
            StatusItemLabel()
        }
        .menuBarExtraStyle(.window)
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let presenter: PanelPresenter

    override init() {
        presenter = PanelPresenter(client: UDSClient(configuration: .applicationDefault))
        super.init()
    }

    func applicationDidFinishLaunching(_: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_: NSApplication) -> Bool {
        false
    }
}
