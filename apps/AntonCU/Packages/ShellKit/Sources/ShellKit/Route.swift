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
        let title: String
        let surface: RouteSurface
        let width: CGFloat
        let height: CGFloat
        let hidden: Int
        let overflows: Bool
    }

    private static let specs: [Route: Spec] = [
        .dashboard: Spec(title: "Menu-bar panel", surface: .panel, width: 420, height: 736, hidden: 84,
                         overflows: true),
        .computerApps: Spec(title: "Computer apps", surface: .panel, width: 560, height: 714, hidden: 0,
                            overflows: false),
        .permissionsOnboarding: Spec(title: "Permissions onboarding", surface: .floating, width: 430,
                                     height: 367, hidden: 0, overflows: false),
        .browserBridge: Spec(title: "Browser bridge", surface: .panel, width: 560, height: 736, hidden: 25,
                             overflows: true),
        .agentConnections: Spec(title: "Agent connections", surface: .panel, width: 560, height: 736,
                                hidden: 243, overflows: true),
        .recordingHud: Spec(title: "Recording HUD", surface: .hud, width: 319, height: 42, hidden: 0, overflows: false),
        .operationPreview: Spec(title: "Operation preview", surface: .preview, width: 320, height: 278,
                                hidden: 0, overflows: false),
        .settingsUpdates: Spec(title: "Settings & updates", surface: .panel, width: 560, height: 714,
                               hidden: 0, overflows: false),
        .securityLocalOnly: Spec(title: "Security & privacy", surface: .panel, width: 560, height: 736,
                                 hidden: 4, overflows: true),
    ]

    private var spec: Spec {
        Route.specs[self] ?? Spec(title: "", surface: .panel, width: 0, height: 0, hidden: 0, overflows: false)
    }

    public var slug: String {
        rawValue
    }

    public var title: String {
        spec.title
    }

    public var screenToken: String {
        String(rawValue.dropFirst(3))
    }

    public var surface: RouteSurface {
        spec.surface
    }

    public var width: CGFloat {
        spec.width
    }

    public var height: CGFloat {
        spec.height
    }

    public var overflows: Bool {
        spec.overflows
    }

    public var hiddenPixels: Int {
        spec.hidden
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
