//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct DashboardView: View {
    let model: DashboardModel
    let presenter: PanelPresenter

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ControlsListView(controls: model.controls, texts: texts) { testID in
                await handle(testID)
            }
            footer
                .padding(.horizontal, 12)
                .padding(.bottom, 8)
        }
        .frame(width: Route.dashboard.width, height: Route.dashboard.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var footer: some View {
        HStack(spacing: 6) {
            Text(verbatim: footerVersionText)
            Text(verbatim: "·")
            VariantCopyText(key: model.updateStateKey)
        }
        .font(.caption)
        .accessibilityElement(children: .combine)
    }

    private var footerVersionText: String {
        let template = LocalizedCopy.rawValue(for: "common.footer.version")
        guard let version = model.runtimeVersion, !version.isEmpty else { return template }
        return template.replacingOccurrences(of: "%@", with: version)
    }

    var texts: [TextSpec] {
        let noticeKeys = [model.launchAgentNoticeKey].compactMap { $0 }
        return specs("""
        panel.subtitle panel.row.computer-apps.subtitle panel.row.browser-bridge.subtitle
        panel.row.safari-mcp.subtitle panel.safari-mcp.note panel.safari-mcp-status.a11y
        panel.section.automatic-connection panel.note.send-setup panel.section.permissions
        panel.permissions.title panel.permissions.note panel.restart-safari-dialog.body
        """, model.errorKeys + noticeKeys) + [TextSpec("common.footer.version"), TextSpec(model.updateStateKey)]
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
