//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

public struct PanelContentView: View {
    let presenter: PanelPresenter

    public init(presenter: PanelPresenter) {
        self.presenter = presenter
    }

    public var body: some View {
        switch presenter.currentRoute {
        case .dashboard:
            DashboardView(model: presenter.dashboard, presenter: presenter)
        case .computerApps:
            ComputerAppsView(model: presenter.computerApps, presenter: presenter)
        case .agentConnections:
            AgentConnectionsView(model: presenter.agentConnections, presenter: presenter)
        case .browserBridge:
            BrowserBridgeView(model: presenter.browserBridge, presenter: presenter)
        case .settingsUpdates:
            SettingsView(model: presenter.settings, presenter: presenter)
        case .securityLocalOnly:
            SecurityView(model: presenter.security, presenter: presenter)
        case .permissionsOnboarding, .operationPreview, .recordingHud:
            EmptyView()
        }
    }
}
