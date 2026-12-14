//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

@main
struct AntonCUApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        MenuBarExtra {
            StatusMenuView(model: appDelegate.model, showStatusCard: { appDelegate.showStatusCard() })
        } label: {
            Image(systemName: "shield")
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = StatusModel(client: UDSClient(configuration: .applicationDefault))
    private lazy var panelController = StatusPanelController(model: model)

    func applicationDidFinishLaunching(_: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
        panelController.show()
    }

    func showStatusCard() {
        panelController.show()
    }
}

@MainActor
struct StatusMenuView: View {
    let model: StatusModel
    let showStatusCard: () -> Void

    var body: some View {
        Text(statusText)
        Button("Open Status Card", action: showStatusCard)
        Button("Refresh") {
            Task { await model.refresh() }
        }
        Divider()
        Button("Quit Anton-CU") {
            NSApplication.shared.terminate(nil)
        }
    }

    private var statusText: String {
        switch model.state {
        case .connecting:
            return "Connecting to the local service…"
        case let .connected(runtimeVersion, appCount):
            return StatusText.connected(runtimeVersion: runtimeVersion, appCount: appCount)
        case let .failed(error):
            return error.displayMessage
        }
    }
}
