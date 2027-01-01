//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
import Observation

// swiftlint:disable file_length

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
    static func terminate(_ perform: @MainActor () -> Void) {
        perform()
    }

    @MainActor
    static func terminateProcess() {
        NSApplication.shared.terminate(nil)
    }

    @MainActor
    static func openNewInstance(_ url: URL) async -> Bool {
        await openNewInstance(url) { url, configuration, completion in
            // Never hand a missing bundle to LaunchServices: report the failure directly.
            guard FileManager.default.fileExists(atPath: url.path) else {
                completion(nil, nil)
                return
            }
            NSWorkspace.shared.openApplication(at: url, configuration: configuration) { app, error in
                completion(app, error)
            }
        }
    }

    @MainActor
    static func openNewInstance(
        _ url: URL,
        open: (
            URL, NSWorkspace.OpenConfiguration,
            @escaping @Sendable (NSRunningApplication?, (any Error)?) -> Void
        ) -> Void
    ) async -> Bool {
        await withCheckedContinuation { continuation in
            let configuration = NSWorkspace.OpenConfiguration()
            configuration.createsNewApplicationInstance = true
            open(url, configuration) { app, _ in
                continuation.resume(returning: app != nil)
            }
        }
    }

    /// Open a fresh instance of this app, then stop the current one.
    @MainActor
    public static func relaunch() async {
        await relaunch(
            bundleURL: Bundle.main.bundleURL,
            open: { await openNewInstance($0) },
            terminate: { terminateProcess() }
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
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!
        case .screenRecording:
            URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")!
        case .privacyAndSecurityRoot:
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
    let guide: PermissionGuideModel
    private(set) var isGuideVisible = false
    @ObservationIgnored var guideHiddenMainPanel = false
    @ObservationIgnored var onRouteChanged: ((Route) -> Void)?
    @ObservationIgnored var onPanelVisibilityChanged: ((Bool) -> Void)?
    @ObservationIgnored var onOnboardingVisibilityChanged: ((Bool) -> Void)?
    @ObservationIgnored var onGuideVisibilityChanged: ((Bool) -> Void)?

    public init(
        client: UDSClient,
        defaults: UserDefaults = .standard,
        openPane: @escaping (GuidePane) -> Void = HostActions.openPane,
        relaunch: @escaping @MainActor () async -> Void = { await HostActions.relaunch() },
        guideSleep: @escaping @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) },
        guideRunTask: @escaping @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
            Task { await body() }
        }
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
        guide = PermissionGuideModel(client: client, sleep: guideSleep, runTask: guideRunTask)
        guide.onOpenPane = { [weak self] pane in
            self?.openPane(pane)
        }
        guide.onApply = relaunch
        guide.onDone = { [weak self] in
            self?.closePermissionGuide()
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
        collapseMainPanel()
        setOnboardingVisible(false)
        navigation.reset()
        onPanelVisibilityChanged?(false)
    }

    private func collapseMainPanel() {
        isPanelVisible = false
        dashboard.panelDidHide()
        computerApps.panelDidHide()
        agentConnections.panelDidHide()
        settings.panelDidHide()
        security.panelDidHide()
        preview.panelDidHide()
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
        if isGuideVisible {
            setGuideVisible(false)
            guide.endSession()
        }
        setOnboardingVisible(true)
        navigation.remember(origin)
        await onboarding.loadGuide()
    }

    public func handleOnboardingAction(_ testID: String) async {
        if testID == "settings-accessibility-toggle" {
            await handleGuideAction(testID)
            return
        }
        await onboarding.handle(testID)
        if testID == "close-onboarding" || (testID == "permissions-finish" && onboarding.step == .applied) {
            if isGuideVisible {
                closePermissionGuide()
            } else {
                _ = dismissOnboarding()
            }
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

extension PanelPresenter {
    /// Show the permission guide for an explicit user action.
    ///
    /// Probes the permissions first: when both required permissions are already granted it does
    /// nothing. Otherwise it hides the main panel, loads the guide, opens the first unmet System
    /// Settings pane, and shows the floating guide panel. This never runs at launch.
    public func beginPermissionGuide(from origin: Route) async {
        if await onboarding.ensurePermissions(), onboarding.permissions.requiredGranted {
            return
        }
        await presentPermissionGuide(from: origin, openPane: true)
    }

    /// Show the permission guide panel without probing permissions or opening System Settings.
    ///
    /// Used only by the verification capture hooks so the guide can be captured on a host whose
    /// permissions are already granted; it has no user-facing entry point.
    public func showPermissionGuideForVerification(from origin: Route) async {
        await presentPermissionGuide(from: origin, openPane: false)
    }

    private func presentPermissionGuide(from origin: Route, openPane: Bool) async {
        let panelWasVisible = isPanelVisible
        if panelWasVisible {
            collapseMainPanel()
            onPanelVisibilityChanged?(false)
        }
        guideHiddenMainPanel = panelWasVisible
        navigation.remember(origin)
        setOnboardingVisible(false)
        await onboarding.loadGuide()
        if openPane {
            self.openPane(firstUnmetPermissionPane())
        }
        startGuideSession()
    }

    /// Close the guide panel, restore the remembered route and show the panel when it was hidden.
    public func closePermissionGuide() {
        setGuideVisible(false)
        guide.endSession()
        _ = dismissOnboarding()
        if guideHiddenMainPanel {
            guideHiddenMainPanel = false
            isPanelVisible = true
            onPanelVisibilityChanged?(true)
        }
        onRouteChanged?(navigation.current)
    }

    public func handleGuideAction(_ testID: String) async {
        switch testID {
        case "guide-close":
            closePermissionGuide()
        case "permissions-apply":
            await guide.apply()
        case "settings-accessibility-toggle":
            await openOnboardingGuidePane()
            startGuideSession()
        default:
            break
        }
    }

    @discardableResult
    private func startGuideSession() -> Bool {
        guard let variant = onboarding.guideVariant else { return false }
        guide.begin(
            variant: variant,
            pane: onboarding.guidePane,
            permissions: onboarding.permissions
        )
        setGuideVisible(true)
        return true
    }

    private func setGuideVisible(_ visible: Bool) {
        guard isGuideVisible != visible else { return }
        if visible, isOnboardingVisible {
            setOnboardingVisible(false)
        }
        isGuideVisible = visible
        if visible {
            guide.panelDidShow()
        } else {
            guide.panelDidHide()
        }
        onGuideVisibilityChanged?(visible)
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
}
