//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

enum PermissionGuidePhase: String, Equatable, Sendable {
    case accessibility
    case screenRecording = "screen_recording"
    case done
}

@MainActor
@Observable
final class PermissionGuideModel {
    static let refreshInterval: Duration = .milliseconds(500)
    static let doneHold: Duration = .seconds(1)
    static let immediateProbeArgs: [String: JSONValue] = [
        "needs_ax": .bool(false), "needs_screen": .bool(false),
    ]

    private let client: UDSClient
    private let sleep: @MainActor (Duration) async throws -> Void
    private let runTask: @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>?
    let refreshInterval: Duration
    let doneHold: Duration

    @ObservationIgnored var onOpenPane: ((GuidePane) -> Void)?
    @ObservationIgnored var onApply: (@MainActor () async -> Void)?
    @ObservationIgnored var onDone: (@MainActor () -> Void)?
    @ObservationIgnored var onPhaseChanged: (() -> Void)?

    private(set) var phase: PermissionGuidePhase = .accessibility
    private(set) var permissions = PermissionSnapshot()
    private(set) var variant: GuideVariant?
    private(set) var guidePane: GuidePane?
    private(set) var lastError: AdminError?
    private(set) var isVisible = false
    private(set) var isUserStarted = false
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var doneTask: Task<Void, Never>?
    @ObservationIgnored private var doneHoldScheduled = false

    init(
        client: UDSClient,
        sleep: @escaping @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) },
        refreshInterval: Duration = PermissionGuideModel.refreshInterval,
        doneHold: Duration = PermissionGuideModel.doneHold,
        runTask: @escaping @MainActor (@escaping @MainActor () async -> Void) -> Task<Void, Never>? = { body in
            Task { await body() }
        }
    ) {
        self.client = client
        self.sleep = sleep
        self.refreshInterval = refreshInterval
        self.doneHold = doneHold
        self.runTask = runTask
    }

    static func phase(for permissions: PermissionSnapshot) -> PermissionGuidePhase {
        if permissions.accessibility != .granted {
            return .accessibility
        }
        if permissions.screenRecording != .granted {
            return .screenRecording
        }
        return .done
    }

    var variantIndex: Int {
        variant == .systemAppProtectionOverride ? 1 : 0
    }

    var titleKey: String {
        phase == .accessibility ? "onboarding.guide" : "onboarding.guide.screen-recording"
    }

    var showsDragAffordance: Bool {
        guard let variant else { return false }
        return AppDragSourceView.showsDragAffordance(variant: variant)
    }

    var hintKey: String {
        switch phase {
        case .accessibility: "onboarding.guide.hint"
        case .screenRecording: "onboarding.guide.screen-recording.hint"
        case .done: "onboarding.result.applied"
        }
    }

    var statusKey: String {
        switch phase {
        case .accessibility:
            permissions.accessibility == .granted
                ? "onboarding.guide.status.on" : "onboarding.guide.status.waiting"
        case .screenRecording:
            permissions.screenRecording == .granted
                ? "onboarding.guide.screen-recording.on"
                : "onboarding.guide.screen-recording.waiting"
        case .done:
            "onboarding.result.applied"
        }
    }

    func begin(variant: GuideVariant, pane: GuidePane?, permissions: PermissionSnapshot) {
        self.variant = variant
        guidePane = pane
        self.permissions = permissions
        lastError = nil
        isUserStarted = true
        setPhase(Self.phase(for: permissions))
    }

    func panelDidShow() {
        guard !isVisible else { return }
        isVisible = true
        startRefreshLoop()
        if phase == .done {
            scheduleDoneHold()
        }
    }

    func panelDidHide() {
        guard isVisible else { return }
        isVisible = false
        refreshTask?.cancel()
        refreshTask = nil
        doneTask?.cancel()
        doneTask = nil
        doneHoldScheduled = false
    }

    func endSession() {
        panelDidHide()
        isUserStarted = false
        variant = nil
        guidePane = nil
        setPhase(.accessibility)
        lastError = nil
    }

    func refreshOnce() async {
        do {
            let reply = try await client.admin(op: "permissions.ensure", args: Self.immediateProbeArgs)
            guard let value = reply.value else {
                lastError = .unexpected(code: "malformed_reply")
                return
            }
            permissions = PermissionSnapshot(json: value)
            lastError = nil
            advance()
        } catch {
            lastError = error
        }
    }

    func apply() async {
        guard phase == .screenRecording, isUserStarted else { return }
        await onApply?()
    }

    func handle(_ testID: String) async {
        if testID == "permissions-apply" {
            await apply()
        }
    }

    private func setPhase(_ newPhase: PermissionGuidePhase) {
        guard phase != newPhase else { return }
        phase = newPhase
        onPhaseChanged?()
    }

    private func advance() {
        if permissions.requiredGranted {
            if phase != .done {
                setPhase(.done)
            }
            scheduleDoneHold()
            return
        }
        guard phase == .accessibility,
              permissions.accessibility == .granted,
              permissions.screenRecording != .granted,
              isUserStarted,
              isVisible
        else { return }
        setPhase(.screenRecording)
        onOpenPane?(.screenRecording)
    }

    private func startRefreshLoop() {
        guard refreshTask == nil else { return }
        refreshTask = runTask { [weak self] in
            while !Task.isCancelled {
                guard let current = self, current.isVisible else { return }
                await current.refreshOnce()
                guard let sleeper = self, sleeper.isVisible else { return }
                do {
                    try await sleeper.sleep(sleeper.refreshInterval)
                } catch {
                    return
                }
            }
        }
    }

    private func scheduleDoneHold() {
        guard phase == .done, isVisible, !doneHoldScheduled else { return }
        doneHoldScheduled = true
        doneTask = runTask { [weak self] in
            guard let current = self else { return }
            let hold = current.doneHold
            do {
                try await current.sleep(hold)
            } catch {
                return
            }
            guard let model = self, model.isVisible, model.phase == .done else { return }
            model.onDone?()
        }
    }

    var texts: [TextSpec] {
        [
            TextSpec("onboarding.guide", variant: variantIndex),
            TextSpec("onboarding.guide.screen-recording", variant: variantIndex),
            TextSpec("onboarding.settings-toggle", variant: variantIndex),
            TextSpec("onboarding.close"),
            TextSpec("onboarding.accessibility"),
            TextSpec("onboarding.screen-recording"),
            TextSpec("onboarding.guide.done"),
            TextSpec(hintKey, variant: variantIndex),
            TextSpec("onboarding.guide.drag", variant: variantIndex),
            TextSpec("onboarding.guide.choose-app"),
            TextSpec(statusKey, variant: variantIndex),
            TextSpec("onboarding.finish"),
            TextSpec("panel.dashboard"),
        ]
    }

    var controls: [ControlSpec] {
        let route = Route.permissionsOnboarding
        let tag = variantIndex
        let showsApp = phase != .done
        return [
            ctl(route, "guide-close", "button", "icon-button", "onboarding.close"),
            ctl(route, "settings-accessibility-toggle", "button", "row", "onboarding.settings-toggle", tag: tag),
            ctl(route, "guide-step-accessibility", "status", "step", "onboarding.accessibility", tag: tag),
            ctl(route, "guide-step-screen-recording", "status", "step", "onboarding.screen-recording", tag: tag),
            ctl(route, "guide-step-done", "status", "step", "onboarding.guide.done", tag: tag),
            ctl(route, "guide-hint", "status", "text", hintKey, tag: tag),
            ctl(route, "guide-app-drag", "button", "drag-row", "onboarding.guide.drag",
                tag: tag, vis: showsApp && showsDragAffordance),
            ctl(route, "guide-app-choose", "status", "row", "onboarding.guide.drag",
                tag: tag, vis: showsApp && !showsDragAffordance),
            ctl(route, "guide-status", "status", "text", statusKey, tag: tag),
            ctl(route, "permissions-apply", "button", "button", "onboarding.finish",
                en: phase == .screenRecording, vis: phase == .screenRecording),
        ]
    }
}
