//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

// swiftlint:disable file_length

public enum MenuBarIcon: String, CaseIterable, Equatable, Sendable {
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
// swiftlint:disable:next type_body_length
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
    @ObservationIgnored var onMenuBarIconChanged: ((MenuBarIcon) -> Void)?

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

    var settingsVersion: String {
        let trimmed = runtimeVersion?.trimmingCharacters(in: .whitespacesAndNewlines)
        let bundle = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String
        return (trimmed?.isEmpty == false ? trimmed : nil) ?? bundle ?? "0"
    }

    var settingsSubtitle: String {
        String(format: LocalizedCopy.rawValue(for: "settings.subtitle"), settingsVersion)
    }

    var aboutBuild: String {
        String(format: LocalizedCopy.rawValue(for: "settings.about.build"), settingsVersion)
    }

    var updateStateText: String {
        if updateState == .upToDate, updateBlockedKey == nil {
            return String(format: LocalizedCopy.rawValue(for: "settings.update-state"), settingsVersion)
        }
        return LocalizedCopy.variantValue(for: updateBadgeKey, variant: 0)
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
            onMenuBarIconChanged?(icon)
        } else if value["menu_bar_icon"] != nil {
            menuBarIcon = .shield
            unknownIconReported = true
            onMenuBarIconChanged?(.shield)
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
            ctl(route, "choose-menu-bar-icon", "button", "button", "settings.menu-bar-icon",
                a11yLabel: "settings.menu-bar-icon.a11y"),
            ctl(route, "choose-language", "button", "button", "settings.language", vis: showsLanguagePicker,
                a11yLabel: "settings.language.a11y"),
            ctl(route, "settings-check-updates", "button", "button", "settings.check-updates",
                tag: updateButtonVariant, en: updateState.isIdle && !isUpdating),
            ctl(route, "update-state", "status", "badge", "settings.update-state",
                v: updateBadgeKey, a11yLabel: "settings.update-state.a11y"),
            ctl(route, "privacy-telemetry", "status", "status-row", "settings.privacy-telemetry"),
            ctl(route, "privacy-cloud", "status", "status-row", "settings.privacy-cloud"),
            ctl(route, "privacy-loopback", "status", "status-row", "settings.privacy-loopback"),
            ctl(route, "provenance-row", "status", "status-row", "settings.provenance"),
            ctl(route, "open-security", "link", "link", "settings.open-security",
                a11yLabel: "settings.privacy.security.a11y"),
        ]
    }
}

struct SettingsView: View {
    let model: SettingsModel
    let presenter: PanelPresenter

    var body: some View {
        PanelScaffold(
            route: .settingsUpdates,
            rootSpec: controls.spec("settings-updates"),
            titleKey: controls.spec("settings-updates").copyKey,
            subtitleText: model.settingsSubtitle,
            showBack: true,
            onBack: { presenter.pop() },
            showFooter: false,
            footer: { EmptyView() },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    proposalNote
                    generalSection
                    updatesSection
                    privacySection
                    aboutSection
                    if let error = model.writeError {
                        CopyText(key: error.copyKey)
                            .font(.antonTiny)
                            .foregroundStyle(Color.danger)
                            .padding(.horizontal, Space.sm)
                            .padding(.top, Space.sm)
                    }
                }
            }
        )
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var proposalNote: some View {
        HStack(spacing: Space.sm) {
            ProposalTagView()
            CopyText(key: "settings.proposal.note")
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
        }
        .padding(.horizontal, Space.sm)
        .padding(.bottom, Space.xs)
    }

    private var generalSection: some View {
        SectionView("settings.section.general") {
            CardView {
                VStack(spacing: 0) {
                    launchRow
                    RowDivider()
                    menuBarIconRow
                    if model.showsLanguagePicker {
                        RowDivider()
                        languageRow
                    }
                }
            }
        }
    }

    private var launchRow: some View {
        let spec = controls.spec("toggle-launch-at-login")
        return RowView(
            icon: .computer,
            titleKey: spec.copyKey,
            subtitleKey: "settings.launch-at-login.subtitle"
        ) {
            SpecSwitch(spec: spec, isOn: model.launchAtLogin) {
                Task { await model.handle(spec.testID) }
            }
        }
    }

    private var menuBarIconRow: some View {
        let spec = controls.spec("choose-menu-bar-icon")
        return RowView(
            icon: .shield,
            titleKey: "settings.menu-bar-icon.title",
            subtitleKey: "settings.menu-bar-icon.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                CopyText(key: "settings.menu-bar-icon.value")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                SpecButton(spec: spec, small: true) {
                    Task { await model.handle(spec.testID) }
                }
            }
        }
    }

    private var languageRow: some View {
        let spec = controls.spec("choose-language")
        return RowView(
            icon: .globe,
            titleKey: "settings.language.title",
            subtitleKey: "settings.language.subtitle"
        ) {
            HStack(spacing: Size.rowTrailingGap) {
                CopyText(key: "settings.language.value")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                SpecButton(spec: spec, small: true) {
                    Task { await model.handle(spec.testID) }
                }
            }
        }
    }

    private var updatesSection: some View {
        let updateSpec = controls.spec("settings-check-updates")
        let stateSpec = controls.spec("update-state")
        return SectionView("settings.section.updates") {
            CardView {
                VStack(alignment: .leading, spacing: Space.sm) {
                    CopyText(key: "settings.updates.note")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                    HStack(alignment: .center, spacing: Size.rowTrailingGap) {
                        VStack(alignment: .leading, spacing: Size.rowSubGap) {
                            CopyText(key: "settings.updates.row")
                                .font(.antonRowTitle)
                                .foregroundStyle(Color.antText)
                            Text(verbatim: model.updateStateText)
                                .font(.antonRowSub)
                                .foregroundStyle(Color.antSecondaryText)
                                .accessibilityElement(children: .ignore)
                                .accessibilityIdentifier(stateSpec.a11y)
                                .accessibilityLabel(
                                    Text(LocalizedStringKey(stateSpec.a11yLabelKey ?? stateSpec.copyKey))
                                )
                                .accessibilityValue(Text(verbatim: model.updateStateText))
                        }
                        Spacer(minLength: 0)
                        SpecButton(spec: updateSpec, variant: .primary, small: true, icon: .refresh) {
                            Task { await model.handle(updateSpec.testID) }
                        }
                    }
                    CopyText(key: "settings.updates.verify-note")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(Inset.cardBody)
            }
        }
    }

    private var privacySection: some View {
        let securitySpec = controls.spec("open-security")
        return SectionView("settings.section.privacy") {
            CardView {
                VStack(spacing: 0) {
                    privacyRow(
                        icon: .eye,
                        testID: "privacy-telemetry",
                        titleKey: "security.telemetry",
                        subtitleKey: "settings.privacy.telemetry.subtitle"
                    )
                    RowDivider()
                    privacyRow(
                        icon: .globe,
                        testID: "privacy-cloud",
                        titleKey: "security.cloud",
                        subtitleKey: "settings.privacy.cloud.subtitle"
                    )
                    RowDivider()
                    privacyRow(
                        icon: .plug,
                        testID: "privacy-loopback",
                        titleKey: "security.loopback",
                        subtitleKey: "settings.privacy.loopback.subtitle"
                    )
                    RowDivider()
                    RowView(
                        icon: .shieldCheck,
                        titleKey: "settings.open-security",
                        subtitleKey: "settings.privacy.security.subtitle"
                    ) {
                        SpecIconButton(spec: securitySpec, icon: .chevronRight, iconSize: Size.statusIconGlyph) {
                            presenter.push(.securityLocalOnly)
                        }
                    }
                }
            }
        }
    }

    private func privacyRow(
        icon: IconName,
        testID: String,
        titleKey: String,
        subtitleKey: String
    ) -> some View {
        let spec = controls.spec(testID)
        return StatusRowView(
            icon: icon,
            titleKey: titleKey,
            subtitleKey: subtitleKey,
            identifier: spec.a11y,
            a11yLabelKey: titleKey,
            a11yValue: LocalizedCopy.variantValue(for: spec.copyKey, variant: 0)
        ) {
            CopyText(key: spec.copyKey)
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
        }
    }

    private var aboutSection: some View {
        let spec = controls.spec("provenance-row")
        return SectionView("settings.section.about") {
            CardView {
                HStack(alignment: .center, spacing: Size.securityLineGap) {
                    IconView(name: .list, size: Size.securityIcon)
                        .foregroundStyle(Color.antSecondaryText)
                    CopyText(key: spec.copyKey)
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                    Spacer(minLength: 0)
                    Text(verbatim: model.aboutBuild)
                        .font(.antonFooterVersion)
                        .foregroundStyle(Color.antSecondaryText)
                }
                .padding(Inset.cardBody)
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier(spec.a11y)
                .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
                .accessibilityValue(Text(verbatim: model.aboutBuild))
            }
        }
    }
}
