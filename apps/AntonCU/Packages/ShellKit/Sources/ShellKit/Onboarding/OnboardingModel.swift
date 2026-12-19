//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

enum GuideVariant: String, Equatable, Sendable {
    case legacyAccessibility = "legacy_accessibility"
    case systemAppProtectionOverride = "system_app_protection_override"
}

enum GuidePane: String, Equatable, Sendable {
    case accessibility
    case systemAppProtectionOverride = "system_app_protection_override"
    case privacyAndSecurityRoot = "privacy_and_security_root"
}

enum GuideState: Equatable, Sendable {
    case loading
    case loaded(GuideVariant, GuidePane)
    case unavailable(AdminError)
}

enum OnboardingStep: String, Equatable, Sendable {
    case idle
    case checked
    case applied
}

@MainActor
@Observable
final class OnboardingModel {
    static let completedKey = "onboarding.completed"

    private let client: UDSClient
    let defaults: UserDefaults
    private(set) var isCardOpen = false
    private(set) var step: OnboardingStep = .idle
    private(set) var guideState: GuideState = .loading
    private(set) var permissions = PermissionSnapshot()
    private(set) var lastError: AdminError?

    init(client: UDSClient, defaults: UserDefaults = .standard) {
        self.client = client
        self.defaults = defaults
    }

    var isCompleted: Bool {
        defaults.bool(forKey: Self.completedKey)
    }

    var guideVariant: GuideVariant? {
        if case let .loaded(variant, _) = guideState {
            return variant
        }
        return nil
    }

    var guidePane: GuidePane? {
        if case let .loaded(_, pane) = guideState {
            return pane
        }
        return nil
    }

    var variantIndex: Int {
        guideVariant == .systemAppProtectionOverride ? 1 : 0
    }

    var guideCopyKey: String {
        CopyKeys.onboardingGuide
    }

    var guideHintKey: String {
        CopyKeys.onboardingGuideHint
    }

    var guideDragKey: String {
        CopyKeys.onboardingGuideDrag
    }

    var settingsToggleKey: String {
        CopyKeys.onboardingSettingsToggle
    }

    var noteKey: String {
        CopyKeys.onboardingNotePermissions
    }

    var relaunchHintKey: String? {
        permissions.screenRecording == .granted ? nil : CopyKeys.onboardingNotePermissions
    }

    var missingPermissionKeys: [String] {
        var keys: [String] = []
        if permissions.accessibility != .granted {
            keys.append(CopyKeys.onboardingAccessibility)
        }
        if permissions.screenRecording != .granted {
            keys.append(CopyKeys.onboardingScreenRecording)
        }
        return keys
    }

    func shouldAutoOpen(permissionMissing: Bool) -> Bool {
        !isCompleted && permissionMissing
    }

    func openGuidePane() -> GuidePane? {
        guidePane
    }

    func close() async {
        await client.close()
    }

    func panelDidOpen() async {
        isCardOpen = true
        await loadGuide()
        _ = await ensurePermissions()
    }

    func loadGuide() async {
        do {
            let reply = try await client.admin(op: "permissions.guide", args: ["kind": .string("accessibility")])
            guard let value = reply.value,
                  let variantRaw = value["variant"]?.string,
                  let variant = GuideVariant(rawValue: variantRaw),
                  let paneRaw = value["pane"]?.string,
                  let pane = GuidePane(rawValue: paneRaw)
            else {
                guideState = .unavailable(.unexpected(code: "invalid_guide"))
                return
            }
            permissions = PermissionSnapshot(json: value)
            guideState = .loaded(variant, pane)
            lastError = nil
        } catch {
            guideState = .unavailable(error)
            lastError = error
        }
    }

    @discardableResult
    func ensurePermissions() async -> Bool {
        do {
            let args: [String: JSONValue] = [
                "needs_ax": .bool(true), "needs_screen": .bool(true), "needs_fda": .bool(true),
            ]
            let reply = try await client.admin(op: "permissions.ensure", args: args)
            guard let value = reply.value else {
                lastError = .unexpected(code: "malformed_reply")
                return false
            }
            permissions = PermissionSnapshot(json: value)
            lastError = nil
            return true
        } catch {
            lastError = error
            return false
        }
    }

    func turnedOn() async {
        guard step == .idle else { return }
        if await ensurePermissions() {
            step = .checked
        }
    }

    func finish() async {
        guard step == .checked, await ensurePermissions(), permissions.requiredGranted else { return }
        step = .applied
        defaults.set(true, forKey: Self.completedKey)
    }

    func dismiss() {
        isCardOpen = false
        defaults.set(true, forKey: Self.completedKey)
    }

    func handle(_ testID: String) async {
        switch testID {
        case "permissions-turned-on":
            await turnedOn()
        case "permissions-finish":
            await finish()
        case "close-onboarding":
            dismiss()
        default:
            break
        }
    }

    var texts: [TextSpec] {
        let variant = variantIndex
        return [
            TextSpec("onboarding.subtitle"),
            TextSpec("onboarding.accessibility.subtitle"),
            TextSpec("onboarding.screen-recording.subtitle"),
            TextSpec("onboarding.full-disk-access.subtitle"),
            TextSpec(CopyKeys.onboardingNotePermissions, variant: variant),
            TextSpec("onboarding.step-1"),
            TextSpec("onboarding.step-2"),
            TextSpec(CopyKeys.onboardingResultChecked),
            TextSpec(CopyKeys.onboardingResultApplied),
            TextSpec(CopyKeys.onboardingGuideHint, variant: variant),
            TextSpec(CopyKeys.onboardingGuideDrag, variant: variant),
            TextSpec(CopyKeys.onboardingGuide, variant: variant),
            TextSpec(CopyKeys.onboardingSettingsToggle, variant: variant),
        ]
    }

    var controls: [ControlSpec] {
        let route = Route.permissionsOnboarding
        return [
            ControlSpec(route: route, testID: "onboarding-card", role: "group", kind: "card",
                        copyKey: CopyKeys.onboardingCard, isVisible: isCardOpen),
            ControlSpec(route: route, testID: "onboarding-guide", role: "group", kind: "panel",
                        copyKey: CopyKeys.onboardingGuide, valueVariant: variantIndex),
            ControlSpec(route: route, testID: "close-onboarding", role: "button", kind: "icon-button",
                        copyKey: CopyKeys.onboardingClose),
            ControlSpec(
                route: route, testID: "onboarding-permission-accessibility", role: "status", kind: "status-row",
                copyKey: CopyKeys.onboardingAccessibility, valueKey: permissions.accessibility.copyKey
            ),
            ControlSpec(
                route: route, testID: "onboarding-permission-screen-recording", role: "status", kind: "status-row",
                copyKey: CopyKeys.onboardingScreenRecording, valueKey: permissions.screenRecording.copyKey
            ),
            ControlSpec(
                route: route, testID: "onboarding-permission-full-disk-access", role: "status", kind: "status-row",
                copyKey: CopyKeys.onboardingFullDiskAccess, valueKey: permissions.fullDiskAccess.copyKey
            ),
            ControlSpec(route: route, testID: "settings-accessibility-toggle", role: "button", kind: "row",
                        copyKey: CopyKeys.onboardingSettingsToggle, valueVariant: variantIndex),
            ControlSpec(route: route, testID: "permissions-turned-on", role: "button", kind: "button",
                        copyKey: CopyKeys.onboardingTurnedOn, isEnabled: step == .idle),
            ControlSpec(route: route, testID: "permissions-finish", role: "button", kind: "button",
                        copyKey: CopyKeys.onboardingFinish, isEnabled: step == .checked),
        ]
    }
}
