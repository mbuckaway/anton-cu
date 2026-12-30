//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
import Observation

public enum HostActions {
    static func safariLaunchDate() -> Date? {
        NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier == "com.apple.Safari" }?.launchDate
    }

    static func openSafari() {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Safari") else { return }
        NSWorkspace.shared.openApplication(at: url, configuration: NSWorkspace.OpenConfiguration())
    }

    @MainActor
    static func quit() {
        NSApplication.shared.terminate(nil)
    }

    public static func openPane(_ pane: GuidePane) {
        NSWorkspace.shared.open(pane.systemSettingsURL)
    }
}

extension GuidePane {
    var systemSettingsURL: URL {
        // Every branch is a constant, percent-valid System Settings URL; force-unwrapping is safe.
        switch self {
        case .accessibility:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!
        case .fullDiskAccess:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")!
        case .screenRecording:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")!
        case .systemAppProtectionOverride, .privacyAndSecurityRoot:
            URL(string: "x-apple.systempreferences:com.apple.preference.security")!
        }
    }
}

@MainActor
@Observable
public final class PanelPresenter {
    let client: UDSClient
    let defaults: UserDefaults
    let openPane: (GuidePane) -> Void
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
    public let hud: RecordingHudModel
    @ObservationIgnored var onRouteChanged: ((Route) -> Void)?
    @ObservationIgnored var onPanelVisibilityChanged: ((Bool) -> Void)?
    @ObservationIgnored var onOnboardingVisibilityChanged: ((Bool) -> Void)?
    @ObservationIgnored public var onMenuBarIconChanged: ((MenuBarIcon) -> Void)?

    public init(
        client: UDSClient,
        defaults: UserDefaults = .standard,
        openPane: @escaping (GuidePane) -> Void = HostActions.openPane
    ) {
        self.client = client
        self.defaults = defaults
        self.openPane = openPane
        dashboard = DashboardModel(client: client)
        computerApps = ComputerAppsModel(client: client)
        onboarding = OnboardingModel(client: client, defaults: defaults)
        agentConnections = AgentConnectionsModel(client: client)
        browserBridge = BrowserBridgeModel(client: client)
        settings = SettingsModel(client: client, defaults: defaults)
        security = SecurityModel(client: client)
        preview = PreviewModel(client: client)
        hud = RecordingHudModel(client: client)
        settings.onMenuBarIconChanged = { [weak self] icon in
            self?.onMenuBarIconChanged?(icon)
        }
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

    func panelDidAppear() {
        if !isPanelVisible {
            show(.dashboard)
        }
    }

    public func setLaunchAgentStatus(_ status: AgentRegistrationStatus) {
        dashboard.setLaunchAgentStatus(status)
    }

    public func start() async {
        guard !onboarding.isCompleted else { return }
        var attempts = 0
        while attempts < 8 {
            if await onboarding.autoOpenIfNeeded() {
                setOnboardingVisible(true)
                navigation.remember(.dashboard)
                return
            }
            guard onboarding.lastError == .disconnected || onboarding.lastError == .unauthorized else {
                return
            }
            attempts += 1
            try? await Task.sleep(for: .milliseconds(250))
        }
    }

    func show(_ route: Route = .dashboard) {
        isPanelVisible = true
        navigation.reset(to: route.isPanelRoute ? route : .dashboard)
        onPanelVisibilityChanged?(true)
        onRouteChanged?(navigation.current)
    }

    func hide() {
        hideState()
        Task { await client.close() }
    }

    public func hideAndClose() async {
        hideState()
        await client.close()
    }

    private func hideState() {
        isPanelVisible = false
        setOnboardingVisible(false)
        navigation.reset()
        dashboard.panelDidHide()
        computerApps.panelDidHide()
        agentConnections.panelDidHide()
        settings.panelDidHide()
        security.panelDidHide()
        preview.panelDidHide()
        onPanelVisibilityChanged?(false)
    }

    func push(_ route: Route) {
        guard isPanelVisible else { return }
        navigation.push(route)
        onRouteChanged?(navigation.current)
    }

    @discardableResult
    func pop() -> Route {
        navigation.pop()
        onRouteChanged?(navigation.current)
        return navigation.current
    }

    func raiseOnboarding(from origin: Route) {
        setOnboardingVisible(true)
        navigation.remember(origin)
    }

    public func handleOnboardingAction(_ testID: String) async {
        await onboarding.handle(testID)
        if testID == "settings-accessibility-toggle", let pane = onboarding.guidePane {
            openPane(pane)
        }
        if testID == "close-onboarding" || (testID == "permissions-finish" && onboarding.step == .applied) {
            _ = dismissOnboarding()
        }
    }

    func handleComputerAppsAction(_ testID: String) async {
        switch testID {
        case "open-accessibility-settings":
            let pane = await computerApps.accessibilityGuidePane() ?? .privacyAndSecurityRoot
            openPane(pane)
        case "open-screen-recording-settings":
            openPane(.screenRecording)
        case "open-full-disk-access-settings":
            openPane(.fullDiskAccess)
        default:
            break
        }
    }

    @discardableResult
    func dismissOnboarding() -> Route? {
        setOnboardingVisible(false)
        return navigation.restoreRemembered()
    }

    private func setOnboardingVisible(_ visible: Bool) {
        guard isOnboardingVisible != visible else { return }
        isOnboardingVisible = visible
        onOnboardingVisibilityChanged?(visible)
    }
}
