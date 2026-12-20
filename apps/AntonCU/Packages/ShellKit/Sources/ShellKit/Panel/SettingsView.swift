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
    let defaults: UserDefaults
    let availableLocalizations: [String]
    private(set) var isVisible = false
    private(set) var isUpdating = false
    private(set) var launchAtLogin = true
    private(set) var menuBarIcon: MenuBarIcon = .shield
    private(set) var unknownIconReported = false
    private(set) var updateState: UpdateBadgeState
    private(set) var pendingUpdate: UpdatePayload?
    private(set) var selectedLanguage: String
    private(set) var runtimeVersion: String?
    private(set) var writeError: AdminError?

    init(
        client: UDSClient,
        defaults: UserDefaults = .standard,
        availableLocalizations: [String] = LanguageSupport.availableLocalizations(Bundle.main.localizations),
        updateState: UpdateBadgeState = .upToDate
    ) {
        self.client = client
        self.defaults = defaults
        self.availableLocalizations = availableLocalizations
        self.updateState = updateState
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
        if let reply = try? await client.admin(op: "status.get", args: nil) {
            runtimeVersion = reply.value?["runtime_version"]?.string
        }
    }

    func panelDidHide() {
        isVisible = false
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
            if let payload = pendingUpdate {
                await performUpdate(op: "update.prepare", args: payload.args, start: .verifying)
            } else {
                await performUpdate(op: "update.check", args: nil, start: .checking)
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

    private func performUpdate(op: String, args: [String: JSONValue]?, start: UpdateBadgeState) async {
        guard isVisible, !isUpdating else { return }
        isUpdating = true
        updateState = start
        writeError = nil
        defer { isUpdating = false }
        do {
            let reply = try await client.admin(op: op, args: args)
            if let raw = reply.value?["state"]?.string, let next = UpdateBadgeState(rawValue: raw) {
                updateState = next
            }
            if let payload = UpdatePayload(json: reply.value) {
                pendingUpdate = payload
            }
        } catch {
            updateState = .failed
            writeError = error
        }
    }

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
                tag: updateState.labelVariant, en: updateState.isIdle && !isUpdating),
            ctl(route, "update-state", "status", "badge", "settings.update-state", v: updateState.copyKey),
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
