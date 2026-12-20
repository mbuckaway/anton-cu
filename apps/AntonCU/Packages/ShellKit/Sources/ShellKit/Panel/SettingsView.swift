//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum MenuBarIcon: String, CaseIterable, Equatable, Sendable {
    case aMark = "a-mark"
    case shield
    case grid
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

@MainActor
@Observable
final class SettingsModel {
    private let client: UDSClient
    let defaults: UserDefaults
    let availableLocalizations: [String]
    private(set) var launchAtLogin = true
    private(set) var menuBarIcon: MenuBarIcon = .shield
    private(set) var unknownIconReported = false
    private(set) var updateState: UpdateBadgeState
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
        await loadSettings()
        if let reply = try? await client.admin(op: "status.get", args: nil) {
            runtimeVersion = reply.value?["runtime_version"]?.string
        }
    }

    func close() async {
        await client.close()
    }

    func loadSettings() async {
        do {
            let reply = try await client.admin(op: "settings.get", args: nil)
            if let value = reply.value {
                applySettings(value)
            }
        } catch {
            writeError = error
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
        switch testID {
        case "toggle-launch-at-login":
            await writeSetting(["launch_at_login": .bool(!launchAtLogin)])
        case "choose-menu-bar-icon":
            let icons = MenuBarIcon.allCases
            let next = icons[((icons.firstIndex(of: menuBarIcon) ?? 1) + 1) % icons.count]
            await writeSetting(["menu_bar_icon": .string(next.rawValue)])
        case "settings-check-updates":
            await performUpdate(op: updateState == .available ? "update.prepare" : "update.check")
        default:
            break
        }
    }

    private func writeSetting(_ args: [String: JSONValue]) async {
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

    private func performUpdate(op: String) async {
        do {
            let reply = try await client.admin(op: op, args: nil)
            if let raw = reply.value?["state"]?.string, let next = UpdateBadgeState(rawValue: raw) {
                updateState = next
            }
            writeError = nil
        } catch {
            updateState = .failed
            writeError = error
        }
    }

    var texts: [TextSpec] {
        [
            "settings.subtitle", "settings.proposal.tag", "settings.proposal.note", "settings.section.general",
            "settings.launch-at-login.subtitle", "settings.menu-bar-icon.title", "settings.menu-bar-icon.subtitle",
            "settings.menu-bar-icon.value", "settings.menu-bar-icon.a11y", "settings.language.title",
            "settings.language.subtitle", "settings.language.value", "settings.language.a11y",
            "settings.section.updates", "settings.updates.note", "settings.updates.row",
            "settings.updates.verify-note", "settings.section.privacy", "settings.privacy.telemetry.subtitle",
            "settings.privacy.cloud.subtitle", "settings.privacy.loopback.subtitle",
            "settings.privacy.security.subtitle", "settings.privacy.security.a11y", "settings.section.about",
            "settings.about.build",
        ].map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.settingsUpdates
        return [
            ctl(r, "settings-updates", "group", "panel", "settings.title"),
            ctl(r, "toggle-launch-at-login", "switch", "switch", "settings.launch-at-login", on: launchAtLogin),
            ctl(r, "choose-menu-bar-icon", "button", "button", "settings.menu-bar-icon"),
            ctl(r, "choose-language", "button", "button", "settings.language", vis: showsLanguagePicker),
            ctl(r, "settings-check-updates", "button", "button", "settings.check-updates",
                tag: updateState.labelVariant, en: updateState.isIdle),
            ctl(r, "update-state", "status", "badge", "settings.update-state", v: updateState.copyKey),
            ctl(r, "privacy-telemetry", "status", "status-row", "settings.privacy-telemetry"),
            ctl(r, "privacy-cloud", "status", "status-row", "settings.privacy-cloud"),
            ctl(r, "privacy-loopback", "status", "status-row", "settings.privacy-loopback"),
            ctl(r, "provenance-row", "status", "status-row", "settings.provenance"),
            ctl(r, "open-security", "link", "link", "settings.open-security"),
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
            } else if testID != "choose-language" {
                await model.handle(testID)
            }
        }
        .frame(width: Route.settingsUpdates.width, height: Route.settingsUpdates.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
    }
}
