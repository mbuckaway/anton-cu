//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct DashboardView: View {
    let model: DashboardModel
    let presenter: PanelPresenter

    var body: some View {
        ControlsListView(controls: model.controls, texts: texts) { testID in
            await handle(testID)
        }
        .frame(width: Route.dashboard.width, height: Route.dashboard.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    var texts: [TextSpec] {
        specs("""
        panel.subtitle panel.row.computer-apps.subtitle panel.row.browser-bridge.subtitle
        panel.row.safari-mcp.subtitle panel.safari-mcp.note panel.safari-mcp-status.a11y
        panel.section.automatic-connection panel.note.send-setup panel.section.permissions
        panel.permissions.title panel.permissions.note panel.restart-safari-dialog.body
        """, model.errorKeys)
    }

    private func handle(_ testID: String) async {
        switch testID {
        case "open-computer-apps", "open-browser-bridge", "open-agent-connections", "open-settings":
            let routes: [String: Route] = [
                "open-computer-apps": .computerApps,
                "open-browser-bridge": .browserBridge,
                "open-agent-connections": .agentConnections,
                "open-settings": .settingsUpdates,
            ]
            if let route = routes[testID] {
                presenter.push(route)
            }
        case "grant-permissions":
            presenter.raiseOnboarding(from: .dashboard)
        default:
            await model.handle(testID)
        }
    }
}
