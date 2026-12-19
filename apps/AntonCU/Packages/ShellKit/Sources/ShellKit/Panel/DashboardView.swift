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
    }

    private var texts: [TextSpec] {
        [
            TextSpec("panel.subtitle"),
            TextSpec("panel.row.computer-apps.subtitle"),
            TextSpec("panel.row.browser-bridge.subtitle"),
            TextSpec("panel.row.safari-mcp.subtitle"),
            TextSpec("panel.safari-mcp.note"),
            TextSpec("panel.safari-mcp-status.a11y"),
            TextSpec("panel.section.automatic-connection"),
            TextSpec("panel.note.send-setup"),
            TextSpec("panel.section.permissions"),
            TextSpec("panel.permissions.title"),
            TextSpec("panel.permissions.note"),
            TextSpec("panel.restart-safari-dialog.body"),
        ]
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
