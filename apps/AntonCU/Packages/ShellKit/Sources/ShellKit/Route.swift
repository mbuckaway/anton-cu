//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics

public enum RouteSurface: String, Sendable, Equatable {
    case panel, floating, hud, preview
}

public enum Route: String, CaseIterable, Sendable, Equatable {
    case dashboard = "01-panel-dashboard"
    case computerApps = "02-computer-apps"
    case permissionsOnboarding = "03-permissions-onboarding"
    case browserBridge = "04-browser-bridge"
    case agentConnections = "05-agent-connections"
    case recordingHud = "06-recording-hud"
    case operationPreview = "07-operation-preview"
    case settingsUpdates = "08-settings-updates"
    case securityLocalOnly = "09-security-local-only"

    private struct Spec {
        let t: String, s: RouteSurface, w: CGFloat, h: CGFloat, d: Int, o: Bool
    }

    private static let specs: [Route: Spec] = [
        .dashboard: Spec(t: "Menu-bar panel", s: .panel, w: 420, h: 736, d: 84, o: true),
        .computerApps: Spec(t: "Computer apps", s: .panel, w: 560, h: 683, d: 0, o: false),
        .permissionsOnboarding: Spec(t: "Permissions onboarding", s: .floating, w: 430, h: 367, d: 0, o: false),
        .browserBridge: Spec(t: "Browser bridge", s: .panel, w: 560, h: 736, d: 25, o: true),
        .agentConnections: Spec(t: "Agent connections", s: .panel, w: 560, h: 736, d: 243, o: true),
        .recordingHud: Spec(t: "Recording HUD", s: .hud, w: 319, h: 42, d: 0, o: false),
        .operationPreview: Spec(t: "Operation preview", s: .preview, w: 320, h: 278, d: 0, o: false),
        .settingsUpdates: Spec(t: "Settings & updates", s: .panel, w: 560, h: 639, d: 0, o: false),
        .securityLocalOnly: Spec(t: "Security & privacy", s: .panel, w: 560, h: 676, d: 0, o: false),
    ]

    private var spec: Spec {
        Route.specs[self] ?? Spec(t: "", s: .panel, w: 0, h: 0, d: 0, o: false)
    }

    public var slug: String {
        rawValue
    }

    public var title: String {
        spec.t
    }

    public var screenToken: String {
        String(rawValue.dropFirst(3))
    }

    public var surface: RouteSurface {
        spec.s
    }

    public var width: CGFloat {
        spec.w
    }

    public var height: CGFloat {
        spec.h
    }

    public var overflows: Bool {
        spec.o
    }

    public var hiddenPixels: Int {
        spec.d
    }

    public var isPanelRoute: Bool {
        surface == .panel
    }

    public var isFloating: Bool {
        surface != .panel
    }

    public static func identifier(_ screen: String, _ testid: String) -> String {
        "anton-cu.\(screen).\(testid)"
    }

    public func identifier(_ testid: String) -> String {
        Route.identifier(screenToken, testid)
    }
}
