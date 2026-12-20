//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

@MainActor
@Observable
public final class PanelPresenter {
    let client: UDSClient
    let defaults: UserDefaults
    private(set) var navigation = PanelNavigation()
    private(set) var isPanelVisible = false
    private(set) var isOnboardingVisible = false
    let dashboard: DashboardModel
    let computerApps: ComputerAppsModel
    let onboarding: OnboardingModel
    let agentConnections: AgentConnectionsModel
    let browserBridge: BrowserBridgeModel
    let settings: SettingsModel
    let security: SecurityModel
    let preview: PreviewModel
    let hud: RecordingHudModel

    public init(client: UDSClient, defaults: UserDefaults = .standard) {
        self.client = client
        self.defaults = defaults
        dashboard = DashboardModel(client: client)
        computerApps = ComputerAppsModel(client: client)
        onboarding = OnboardingModel(client: client, defaults: defaults)
        agentConnections = AgentConnectionsModel(client: client)
        browserBridge = BrowserBridgeModel(client: client)
        settings = SettingsModel(client: client, defaults: defaults)
        security = SecurityModel(client: client)
        preview = PreviewModel(client: client)
        hud = RecordingHudModel()
    }

    var statusItemCount: Int {
        1
    }

    var hasDropdownMenu: Bool {
        false
    }

    var currentRoute: Route {
        navigation.current
    }

    var rememberedDestination: Route? {
        navigation.rememberedDestination
    }

    func statusItemClicked() {
        toggle()
    }

    func toggle() {
        if isPanelVisible {
            hide()
        } else {
            show(.dashboard)
        }
    }

    func show(_ route: Route = .dashboard) {
        isPanelVisible = true
        navigation.reset(to: route.isPanelRoute ? route : .dashboard)
    }

    func hide() {
        isPanelVisible = false
        isOnboardingVisible = false
        navigation.reset()
        dashboard.panelDidHide()
        computerApps.panelDidHide()
    }

    func push(_ route: Route) {
        guard isPanelVisible else { return }
        navigation.push(route)
    }

    @discardableResult
    func pop() -> Route {
        navigation.pop()
    }

    func raiseOnboarding(from origin: Route) {
        isOnboardingVisible = true
        navigation.remember(origin)
    }

    @discardableResult
    func dismissOnboarding() -> Route? {
        isOnboardingVisible = false
        return navigation.restoreRemembered()
    }
}
