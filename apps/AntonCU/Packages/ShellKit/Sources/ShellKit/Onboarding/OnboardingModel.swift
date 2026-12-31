//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

enum GuideVariant: String, Equatable, Sendable {
    case legacyAccessibility = "legacy_accessibility"
    case systemAppProtectionOverride = "system_app_protection_override"
}

public enum GuidePane: String, Equatable, Sendable {
    case accessibility
    case systemAppProtectionOverride = "system_app_protection_override"
    case privacyAndSecurityRoot = "privacy_and_security_root"
    case fullDiskAccess = "full_disk_access"
    case screenRecording = "screen_recording"
}

enum GuideState: Equatable, Sendable {
    case loading
    case loaded(GuideVariant, GuidePane)
    case unavailable(AdminError)
}

enum OnboardingStep: String, Equatable, Sendable {
    case idle, checked, applied
}

@MainActor
@Observable
final class OnboardingModel {
    static let completedKey = "onboarding.completed"

    private let client: UDSClient
    let defaults: UserDefaults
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

    var guidePaneToken: String? {
        guidePane?.rawValue
    }

    var variantIndex: Int {
        guideVariant == .systemAppProtectionOverride ? 1 : 0
    }

    let guideCopyKey = "onboarding.guide"
    let guideHintKey = "onboarding.guide.hint"
    let guideDragKey = "onboarding.guide.drag"
    let settingsToggleKey = "onboarding.settings-toggle"

    var hasMissingRequiredPermission: Bool {
        permissions.accessibility != .granted || permissions.screenRecording != .granted
    }

    var missingPermissionKeys: [String] {
        var keys: [String] = []
        if permissions.accessibility != .granted {
            keys.append("onboarding.accessibility")
        }
        if permissions.screenRecording != .granted {
            keys.append("onboarding.screen-recording")
        }
        return keys
    }

    var errorKeys: [String] {
        if let lastError {
            return [lastError.copyKey]
        }
        if case let .unavailable(error) = guideState {
            return [error.copyKey]
        }
        return []
    }

    func shouldAutoOpen(permissionMissing: Bool) -> Bool {
        !isCompleted && permissionMissing
    }

    func autoOpenIfNeeded() async -> Bool {
        guard !isCompleted, await ensurePermissions() else { return false }
        return shouldAutoOpen(permissionMissing: hasMissingRequiredPermission)
    }

    func panelDidOpen() async {
        await loadGuide()
        _ = await ensurePermissions()
    }

    func loadGuide() async {
        do {
            let reply = try await client.admin(op: "permissions.guide", args: ["kind": .string("accessibility")])
            switch GuideReply.parse(reply.value) {
            case let .success(guide):
                permissions = PermissionSnapshot(json: reply.value)
                guideState = .loaded(guide.variant, guide.pane)
                lastError = nil
            case let .failure(error):
                guideState = .unavailable(error)
                lastError = error
            }
        } catch {
            guideState = .unavailable(error)
            lastError = error
        }
    }

    /// Probe the current values without waiting.
    ///
    /// `needs_ax:false, needs_screen:false` makes the service's `wait_satisfied` true on the
    /// first probe, so the reply returns immediately instead of waiting up to the 240 s default.
    /// The service remains the permission authority; this only reads its probe result.
    @discardableResult
    func ensurePermissions() async -> Bool {
        do {
            let args: [String: JSONValue] = [
                "needs_ax": .bool(false), "needs_screen": .bool(false), "needs_fda": .bool(true),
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
        let base = specs("""
        onboarding.subtitle onboarding.accessibility.subtitle onboarding.screen-recording.subtitle
        onboarding.full-disk-access.subtitle onboarding.step-1 onboarding.step-2 onboarding.result.checked
        onboarding.result.applied
        """)
        let keys = ["onboarding.note.permissions", "onboarding.guide.hint", "onboarding.guide.drag",
                    "onboarding.guide", "onboarding.settings-toggle"]
        return base + keys.map { TextSpec($0, variant: variant) } + errorKeys.map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let route = Route.permissionsOnboarding
        return [
            ctl(route, "onboarding-card", "group", "card", "onboarding.card"),
            ctl(route, "onboarding-guide", "group", "panel", "onboarding.guide", tag: variantIndex,
                text: guidePaneToken),
            ctl(route, "close-onboarding", "button", "icon-button", "onboarding.close"),
            ctl(route, "onboarding-permission-accessibility", "status", "status-row",
                "onboarding.accessibility", v: permissions.accessibility.copyKey),
            ctl(route, "onboarding-permission-screen-recording", "status", "status-row",
                "onboarding.screen-recording", v: permissions.screenRecording.copyKey),
            ctl(route, "onboarding-permission-full-disk-access", "status", "status-row",
                "onboarding.full-disk-access", v: permissions.fullDiskAccess.copyKey),
            ctl(route, "settings-accessibility-toggle", "button", "row", "onboarding.settings-toggle",
                tag: variantIndex),
            ctl(route, "permissions-turned-on", "button", "button", "onboarding.turned-on", en: step == .idle),
            ctl(route, "permissions-finish", "button", "button", "onboarding.finish", en: step == .checked),
        ]
    }
}
