//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics

public enum RouteSurface: String, Sendable, Equatable {
    case panel
    case floating
    case hud
    case preview
}

public enum Route: CaseIterable, Sendable, Equatable {
    case dashboard
    case computerApps
    case permissionsOnboarding
    case browserBridge
    case agentConnections
    case recordingHud
    case operationPreview
    case settingsUpdates
    case securityLocalOnly

    public var slug: String {
        switch self {
        case .dashboard: return "01-panel-dashboard"
        case .computerApps: return "02-computer-apps"
        case .permissionsOnboarding: return "03-permissions-onboarding"
        case .browserBridge: return "04-browser-bridge"
        case .agentConnections: return "05-agent-connections"
        case .recordingHud: return "06-recording-hud"
        case .operationPreview: return "07-operation-preview"
        case .settingsUpdates: return "08-settings-updates"
        case .securityLocalOnly: return "09-security-local-only"
        }
    }

    public var title: String {
        switch self {
        case .dashboard: return "Menu-bar panel"
        case .computerApps: return "Computer apps"
        case .permissionsOnboarding: return "Permissions onboarding"
        case .browserBridge: return "Browser bridge"
        case .agentConnections: return "Agent connections"
        case .recordingHud: return "Recording HUD"
        case .operationPreview: return "Operation preview"
        case .settingsUpdates: return "Settings & updates"
        case .securityLocalOnly: return "Security & privacy"
        }
    }

    public var screenToken: String {
        String(slug.dropFirst(3))
    }

    public var surface: RouteSurface {
        switch self {
        case .dashboard, .computerApps, .browserBridge, .agentConnections, .settingsUpdates, .securityLocalOnly:
            return .panel
        case .permissionsOnboarding: return .floating
        case .recordingHud: return .hud
        case .operationPreview: return .preview
        }
    }

    public var width: CGFloat {
        switch self {
        case .dashboard: return 420
        case .permissionsOnboarding: return 430
        case .recordingHud: return 319
        case .operationPreview: return 320
        case .computerApps, .browserBridge, .agentConnections, .settingsUpdates, .securityLocalOnly: return 560
        }
    }

    public var height: CGFloat {
        switch self {
        case .permissionsOnboarding: return 367
        case .recordingHud: return 42
        case .operationPreview: return 278
        case .computerApps, .settingsUpdates: return 714
        case .dashboard, .browserBridge, .agentConnections, .securityLocalOnly: return 736
        }
    }

    public var overflows: Bool {
        switch self {
        case .dashboard, .browserBridge, .agentConnections, .securityLocalOnly: return true
        case .computerApps, .permissionsOnboarding, .recordingHud, .operationPreview, .settingsUpdates: return false
        }
    }

    public var hiddenPixels: Int {
        switch self {
        case .dashboard: return 84
        case .browserBridge: return 25
        case .agentConnections: return 243
        case .securityLocalOnly: return 4
        case .computerApps, .permissionsOnboarding, .recordingHud, .operationPreview, .settingsUpdates: return 0
        }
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
