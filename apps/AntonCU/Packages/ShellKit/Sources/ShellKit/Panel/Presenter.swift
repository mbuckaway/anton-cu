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

    @MainActor
    public static func terminate() {
        terminate { NSApplication.shared.terminate(nil) }
    }

    @MainActor
    static func terminate(_ perform: @MainActor () -> Void) {
        perform()
    }

    /// Open a fresh instance of this app, then stop the current one.
    @MainActor
    public static func relaunch() async {
        await relaunch(
            bundleURL: Bundle.main.bundleURL,
            open: { url in
                await withCheckedContinuation { continuation in
                    let configuration = NSWorkspace.OpenConfiguration()
                    configuration.createsNewApplicationInstance = true
                    NSWorkspace.shared.openApplication(at: url, configuration: configuration) { app, _ in
                        continuation.resume(returning: app != nil)
                    }
                }
            },
            terminate: terminate
        )
    }

    @MainActor
    static func relaunch(
        bundleURL: URL,
        open: @MainActor (URL) async -> Bool,
        terminate: @MainActor () -> Void
    ) async {
        guard await open(bundleURL) else { return }
        terminate()
    }

    public static func openPane(_ pane: GuidePane) {
        _ = openPane(pane) { NSWorkspace.shared.open($0) }
    }

    @discardableResult
    static func openPane(_ pane: GuidePane, open: (URL) -> Bool) -> Bool {
        if open(pane.systemSettingsURL) {
            return true
        }
        guard let legacyURL = pane.legacySystemSettingsURL else { return false }
        return open(legacyURL)
    }
}

extension GuidePane {
    /// The modern Privacy & Security extension deep link (spike 28).
    var systemSettingsURL: URL {
        // Every branch is a constant, percent-valid System Settings URL; force-unwrapping is safe.
        switch self {
        case .accessibility, .systemAppProtectionOverride:
            URL(string: "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility")!
        case .screenRecording:
            URL(string: "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture")!
        case .fullDiskAccess:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")!
        case .privacyAndSecurityRoot:
            URL(string: "x-apple.systempreferences:com.apple.preference.security")!
        }
    }

    /// The legacy pane URL, opened only when the modern URL fails to open.
    var legacySystemSettingsURL: URL? {
        // Every branch is a constant, percent-valid System Settings URL; force-unwrapping is safe.
        switch self {
        case .accessibility:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!
        case .systemAppProtectionOverride:
            URL(string: "x-apple.systempreferences:com.apple.preference.security")!
        case .screenRecording:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")!
        case .fullDiskAccess, .privacyAndSecurityRoot:
            nil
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
                await onboarding.loadGuide()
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

    func raiseOnboarding(from origin: Route) async {
        setOnboardingVisible(true)
        navigation.remember(origin)
        await onboarding.loadGuide()
    }

    /// Show the permission guide for an explicit user action.
    ///
    /// Loads the guide and opens the first unmet System Settings pane. This never runs at launch.
    /// Phase 3 extends this method to show the floating guide panel; the pane-open step stays.
    public func beginPermissionGuide(from origin: Route) async {
        await raiseOnboarding(from: origin)
        openPane(firstUnmetPermissionPane())
    }

    private func firstUnmetPermissionPane() -> GuidePane {
        let permissions = onboarding.permissions
        if permissions.accessibility != .granted {
            return onboarding.guidePane ?? .accessibility
        }
        if permissions.screenRecording != .granted {
            return .screenRecording
        }
        return onboarding.guidePane ?? .accessibility
    }

    public func handleOnboardingAction(_ testID: String) async {
        await onboarding.handle(testID)
        if testID == "settings-accessibility-toggle" {
            await openOnboardingGuidePane()
        }
        if testID == "close-onboarding" || (testID == "permissions-finish" && onboarding.step == .applied) {
            _ = dismissOnboarding()
        }
    }

    private func openOnboardingGuidePane() async {
        if onboarding.guidePane == nil {
            await onboarding.loadGuide()
        }
        openPane(onboarding.guidePane ?? .accessibility)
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
