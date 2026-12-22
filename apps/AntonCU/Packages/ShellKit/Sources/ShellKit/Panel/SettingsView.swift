//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum MenuBarIcon: String, CaseIterable, Equatable, Sendable {
    case aMark = "a-mark", shield, grid
}

enum UpdateBadgeState: String, CaseIterable, Equatable, Sendable {
    case checking, available, verifying, applying, failed
    case upToDate = "up-to-date"

    init?(serviceState: String?) {
        switch serviceState {
        case "checking": self = .checking
        case "available": self = .available
        case "verifying": self = .verifying
        case "applying": self = .applying
        case "failed": self = .failed
        case "up-to-date", "up_to_date", "upToDate": self = .upToDate
        default: return nil
        }
    }

    var copyKey: String {
        "state.update.\(rawValue)"
    }

    var isIdle: Bool {
        self == .upToDate || self == .available || self == .failed
    }

    var labelVariant: Int {
        switch self {
        case .available: return 1
        case .verifying, .applying: return 2
        case .upToDate, .failed, .checking: return 0
        }
    }

    func labelVariant(staged: Bool) -> Int {
        if self == .available, staged {
            return 2
        }
        return labelVariant
    }
}

struct UpdatePayload: Equatable, Sendable {
    let version: String
    let assetURL: String
    let sha256: String
    let signatureURL: String

    init?(json: JSONValue?) {
        guard let version = json?["version"]?.string, let assetURL = json?["asset_url"]?.string,
              let sha256 = json?["sha256"]?.string, let signatureURL = json?["signature_url"]?.string
        else {
            return nil
        }
        self.version = version
        self.assetURL = assetURL
        self.sha256 = sha256
        self.signatureURL = signatureURL
    }

    var args: [String: JSONValue] {
        ["version": .string(version), "asset_url": .string(assetURL),
         "sha256": .string(sha256), "signature_url": .string(signatureURL)]
    }
}

@MainActor
@Observable
final class SettingsModel {
    private let client: UDSClient
    private let updateHelper: any UpdateHelperRunner
    private let announce: @MainActor (String) -> Void
    let defaults: UserDefaults
    let availableLocalizations: [String]
    private(set) var isVisible = false
    private(set) var isUpdating = false
    private(set) var launchAtLogin = true
    private(set) var menuBarIcon: MenuBarIcon = .shield
    private(set) var unknownIconReported = false
    private(set) var updateState: UpdateBadgeState
    private(set) var pendingUpdate: UpdatePayload?
    private(set) var staged = false
    private(set) var updateBlockedKey: String?
    private(set) var selectedLanguage: String
    private(set) var runtimeVersion: String?
    private(set) var writeError: AdminError?
    private var lastAnnouncedBadgeKey: String?

    init(
        client: UDSClient,
        defaults: UserDefaults = .standard,
        availableLocalizations: [String] = LanguageSupport.availableLocalizations(Bundle.main.localizations),
        updateState: UpdateBadgeState = .upToDate,
        updateHelper: any UpdateHelperRunner = ProcessUpdateHelperRunner(),
        announce: @escaping @MainActor (String) -> Void = AccessibilityAnnouncement.post
    ) {
        self.client = client
        self.defaults = defaults
        self.availableLocalizations = availableLocalizations
        self.updateState = updateState
        self.updateHelper = updateHelper
        self.announce = announce
        lastAnnouncedBadgeKey = updateState.copyKey
        let stored = defaults.string(forKey: "language")
        let valid = stored.flatMap { availableLocalizations.contains($0) ? $0 : nil }
        let preferred = Locale.preferredLanguages.first { code in
            availableLocalizations.contains { code == $0 || code.hasPrefix("\($0)-") }
        }.flatMap { code in availableLocalizations.first { code == $0 || code.hasPrefix("\($0)-") } }
        let fallback = availableLocalizations.contains("en") ? "en" : (availableLocalizations.first ?? "en")
        selectedLanguage = valid ?? preferred ?? fallback
    }

    var showsLanguagePicker: Bool {
        LanguageSupport.showsLanguagePicker(availableLocalizations)
    }

    var updateBadgeKey: String {
        updateBlockedKey ?? updateState.copyKey
    }

    private var updateButtonVariant: Int {
        if staged {
            return 2
        }
        if updateState == .failed, pendingUpdate != nil {
            return 1
        }
        return updateState.labelVariant(staged: staged)
    }

    func panelDidOpen() async {
        isVisible = true
        do {
            let reply = try await client.admin(op: "settings.get", args: nil)
            if let value = reply.value {
                applySettings(value)
            }
            writeError = nil
        } catch {
            writeError = error
        }
        await refreshStatus()
    }

    func panelDidHide() {
        isVisible = false
    }

    private func refreshStatus() async {
        guard isVisible else { return }
        if let reply = try? await client.admin(op: "status.get", args: nil) {
            runtimeVersion = reply.value?["runtime_version"]?.string
        }
    }

    private func applySettings(_ value: JSONValue) {
        if let login = value["launch_at_login"]?.bool {
            launchAtLogin = login
        }
        if let raw = value["menu_bar_icon"]?.string, let icon = MenuBarIcon(rawValue: raw) {
            menuBarIcon = icon
            unknownIconReported = false
        } else if value["menu_bar_icon"] != nil {
            menuBarIcon = .shield
            unknownIconReported = true
        }
    }

    func setLanguage(_ code: String) {
        guard availableLocalizations.contains(code) else { return }
        defaults.set(code, forKey: "language")
        selectedLanguage = code
    }

    func handle(_ testID: String) async {
        guard isVisible else { return }
        switch testID {
        case "toggle-launch-at-login":
            await writeSetting(["launch_at_login": .bool(!launchAtLogin)])
        case "choose-menu-bar-icon":
            let icons = MenuBarIcon.allCases
            let next = icons[((icons.firstIndex(of: menuBarIcon) ?? 1) + 1) % icons.count]
            await writeSetting(["menu_bar_icon": .string(next.rawValue)])
        case "choose-language":
            guard showsLanguagePicker,
                  let index = availableLocalizations.firstIndex(of: selectedLanguage) else { return }
            setLanguage(availableLocalizations[(index + 1) % availableLocalizations.count])
        case "settings-check-updates":
            guard !isUpdating else { return }
            if staged {
                await applyUpdate()
            } else if let payload = pendingUpdate {
                await prepareUpdate(payload)
            } else {
                await checkForUpdate()
            }
        default:
            break
        }
    }

    private func writeSetting(_ args: [String: JSONValue]) async {
        guard isVisible else { return }
        do {
            let reply = try await client.admin(op: "settings.set", args: args)
            guard let value = reply.value else {
                writeError = .unexpected(code: "malformed_reply")
                return
            }
            applySettings(value)
            writeError = nil
        } catch {
            writeError = error
        }
    }

    private func checkForUpdate() async {
        guard isVisible, !isUpdating else { return }
        isUpdating = true
        setBadgeState(.checking)
        writeError = nil
        defer { isUpdating = false }
        do {
            let reply = try await client.admin(op: "update.check", args: nil)
            let rawState = reply.value?["state"]?.string
            switch rawState {
            case "available":
                pendingUpdate = UpdatePayload(json: reply.value)
                staged = false
                setBadgeState(.available)
            case "up-to-date":
                pendingUpdate = nil
                staged = false
                setBadgeState(.upToDate)
            case "failed":
                let code = reply.value?["error_code"]?.string ?? "update_failed"
                staged = false
                setBadgeState(.failed)
                writeError = AdminError(code: code)
            default:
                staged = false
                setBadgeState(.failed)
                writeError = .unexpected(code: "malformed_reply")
            }
        } catch {
            staged = false
            setBadgeState(.failed)
            writeError = error
        }
    }

    private func prepareUpdate(_ payload: UpdatePayload) async {
        guard isVisible, !isUpdating else { return }
        isUpdating = true
        setBadgeState(.verifying)
        writeError = nil
        defer { isUpdating = false }
        do {
            let reply = try await client.admin(op: "update.prepare", args: payload.args)
            let state = reply.value?["state"]?.string
            let stagedNow = reply.value?["staged"]?.bool ?? false
            if state == "available", stagedNow {
                staged = true
                setBadgeState(.available)
            } else {
                staged = false
                setBadgeState(.failed)
                writeError = .unexpected(code: "malformed_reply")
            }
        } catch {
            staged = false
            setBadgeState(.failed)
            writeError = error
        }
    }

    private func applyUpdate() async {
        guard isVisible, !isUpdating else { return }
        isUpdating = true
        setBadgeState(.applying)
        writeError = nil
        defer { isUpdating = false }
        let outcome = await updateHelper.run()
        await handleHelperOutcome(outcome)
    }

    private func handleHelperOutcome(_ outcome: UpdateHelperOutcome) async {
        switch outcome {
        case .ok:
            await refreshStatus()
            pendingUpdate = nil
            staged = false
            setBadgeState(.upToDate)
        case let .failed(errorCode) where errorCode == "update_blocked_recording":
            setBlockedUpdate("state.update.blocked-recording")
        case let .failed(errorCode) where errorCode == "update_blocked_operation":
            setBlockedUpdate("state.update.blocked-operation")
        case let .failed(errorCode):
            setBadgeState(.failed)
            writeError = .unexpected(code: errorCode)
        case .launchFailed:
            setBadgeState(.failed)
            writeError = .unexpected(code: "update_helper_launch_failed")
        case .timedOut:
            setBadgeState(.failed)
            writeError = .unexpected(code: "update_helper_timed_out")
        case .malformedOutput:
            setBadgeState(.failed)
            writeError = .unexpected(code: "update_helper_malformed_output")
        }
    }

    private func setBadgeState(_ state: UpdateBadgeState) {
        updateBlockedKey = nil
        updateState = state
        announceBadgeIfChanged()
    }

    private func setBlockedUpdate(_ key: String) {
        updateState = .available
        updateBlockedKey = key
        announceBadgeIfChanged()
    }

    private func announceBadgeIfChanged() {
        let key = updateBadgeKey
        guard key != lastAnnouncedBadgeKey else { return }
        lastAnnouncedBadgeKey = key
        announce(LocalizedCopy.variantValue(for: key, variant: 0))
    }
}

extension SettingsModel {
    var texts: [TextSpec] {
        specs("""
        settings.subtitle settings.proposal.tag settings.proposal.note settings.section.general
        settings.launch-at-login.subtitle settings.menu-bar-icon.title settings.menu-bar-icon.subtitle
        settings.menu-bar-icon.value settings.menu-bar-icon.a11y settings.language.title settings.language.subtitle
        settings.language.value settings.language.a11y settings.section.updates
        settings.updates.note settings.updates.row settings.updates.verify-note settings.section.privacy
        settings.privacy.telemetry.subtitle settings.privacy.cloud.subtitle settings.privacy.loopback.subtitle
        settings.privacy.security.subtitle settings.privacy.security.a11y settings.section.about settings.about.build
        """, writeError.map { [$0.copyKey] } ?? [])
    }

    var controls: [ControlSpec] {
        let route = Route.settingsUpdates
        return [
            ctl(route, "settings-updates", "group", "panel", "settings.title"),
            ctl(route, "toggle-launch-at-login", "switch", "switch", "settings.launch-at-login", on: launchAtLogin),
            ctl(route, "choose-menu-bar-icon", "button", "button", "settings.menu-bar-icon"),
            ctl(route, "choose-language", "button", "button", "settings.language", vis: showsLanguagePicker),
            ctl(route, "settings-check-updates", "button", "button", "settings.check-updates",
                tag: updateButtonVariant, en: updateState.isIdle && !isUpdating),
            ctl(route, "update-state", "status", "badge", "settings.update-state",
                v: updateBadgeKey, a11yLabel: "settings.update-state.a11y"),
            ctl(route, "privacy-telemetry", "status", "status-row", "settings.privacy-telemetry"),
            ctl(route, "privacy-cloud", "status", "status-row", "settings.privacy-cloud"),
            ctl(route, "privacy-loopback", "status", "status-row", "settings.privacy-loopback"),
            ctl(route, "provenance-row", "status", "status-row", "settings.provenance"),
            ctl(route, "open-security", "link", "link", "settings.open-security"),
        ]
    }
}

struct SettingsView: View {
    let model: SettingsModel
    let presenter: PanelPresenter

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            if testID == "open-security" {
                presenter.push(.securityLocalOnly)
            } else {
                await model.handle(testID)
            }
        }
        .frame(width: Route.settingsUpdates.width, height: Route.settingsUpdates.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }
}
