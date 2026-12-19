//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

/// The host content view; routes 04-09 land with their route tasks.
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
                OnboardingCard(model: presenter.onboarding)
            default:
                EmptyView()
            }
            if presenter.isOnboardingVisible {
                OnboardingCard(model: presenter.onboarding)
            }
        }
    }
}
