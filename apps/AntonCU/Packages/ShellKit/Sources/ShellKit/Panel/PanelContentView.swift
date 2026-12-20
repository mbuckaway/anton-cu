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
        ZStack(alignment: .topLeading) {
            switch presenter.currentRoute {
            case .dashboard:
                DashboardView(model: presenter.dashboard, presenter: presenter)
            case .computerApps:
                ComputerAppsView(model: presenter.computerApps, presenter: presenter)
            case .permissionsOnboarding:
                OnboardingCard(model: presenter.onboarding) { await presenter.handleOnboardingAction($0) }
            case .agentConnections:
                AgentConnectionsView(model: presenter.agentConnections)
            case .browserBridge:
                BrowserBridgeView(model: presenter.browserBridge)
            case .settingsUpdates:
                SettingsView(model: presenter.settings, presenter: presenter)
            case .securityLocalOnly:
                SecurityView(model: presenter.security)
            case .operationPreview:
                PreviewWindow(model: presenter.preview)
            case .recordingHud:
                RecordingHudView(model: presenter.hud)
            }
            if presenter.isOnboardingVisible {
                OnboardingCard(model: presenter.onboarding) { await presenter.handleOnboardingAction($0) }
            }
        }
        .onAppear { presenter.panelDidAppear() }
        .onDisappear { presenter.hide() }
    }
}
