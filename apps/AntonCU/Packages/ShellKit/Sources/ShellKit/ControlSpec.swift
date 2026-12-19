//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

/// One rendered control descriptor; the view draws from it and tests assert the frozen identity.
struct ControlSpec: Equatable, Sendable, Identifiable {
    let testID: String
    let screen: String
    let role: String
    let kind: String
    let copyKey: String
    let valueKey: String?
    let valueVariant: Int
    let valueText: String?
    let isEnabled: Bool
    let isVisible: Bool
    let isOn: Bool?

    var a11y: String {
        Route.identifier(screen, testID)
    }

    var id: String {
        a11y
    }

    init(
        route: Route,
        testID: String,
        role: String,
        kind: String,
        copyKey: String,
        valueKey: String? = nil,
        valueVariant: Int = 0,
        valueText: String? = nil,
        isEnabled: Bool = true,
        isVisible: Bool = true,
        isOn: Bool? = nil
    ) {
        screen = route.screenToken
        self.testID = testID
        self.role = role
        self.kind = kind
        self.copyKey = copyKey
        self.valueKey = valueKey
        self.valueVariant = valueVariant
        self.valueText = valueText
        self.isEnabled = isEnabled
        self.isVisible = isVisible
        self.isOn = isOn
    }
}

struct TextSpec: Equatable, Sendable, Identifiable {
    let copyKey: String
    let variant: Int
    var id: String {
        "\(copyKey)#\(variant)"
    }

    init(_ copyKey: String, variant: Int = 0) {
        self.copyKey = copyKey
        self.variant = variant
    }
}

enum PermissionValue: String, Equatable, Sendable {
    case granted
    case missing
    case needsAction
    case notRequired
    case optional
    case unknown

    init(json: JSONValue?) {
        switch json {
        case let .bool(value):
            self = value ? .granted : .missing
        case let .string(value):
            switch value {
            case "granted", "ok": self = .granted
            case "missing", "denied": self = .missing
            case "needs_action", "needs-action": self = .needsAction
            case "not_required", "not-required": self = .notRequired
            case "optional": self = .optional
            default: self = .unknown
            }
        default:
            self = .unknown
        }
    }

    var copyKey: String? {
        switch self {
        case .granted: return CopyKeys.statePermissionGranted
        case .missing: return CopyKeys.statePermissionMissing
        case .needsAction: return CopyKeys.statePermissionNeedsAction
        case .notRequired: return CopyKeys.statePermissionNotRequired
        case .optional: return CopyKeys.statePermissionOptional
        case .unknown: return nil
        }
    }
}

struct PermissionSnapshot: Equatable, Sendable {
    var accessibility: PermissionValue = .unknown
    var screenRecording: PermissionValue = .unknown
    var inputMonitoring: PermissionValue = .unknown
    var fullDiskAccess: PermissionValue = .unknown

    init(
        accessibility: PermissionValue = .unknown,
        screenRecording: PermissionValue = .unknown,
        inputMonitoring: PermissionValue = .unknown,
        fullDiskAccess: PermissionValue = .unknown
    ) {
        self.accessibility = accessibility
        self.screenRecording = screenRecording
        self.inputMonitoring = inputMonitoring
        self.fullDiskAccess = fullDiskAccess
    }

    init(json: JSONValue?) {
        let source = json?["permissions"] ?? json
        accessibility = PermissionValue(json: source?["accessibility"])
        screenRecording = PermissionValue(json: source?["screen_recording"])
        inputMonitoring = PermissionValue(json: source?["input_monitoring"])
        fullDiskAccess = PermissionValue(json: source?["full_disk_access"] ?? source?["fda"])
    }

    var requiredGranted: Bool {
        accessibility == .granted && screenRecording == .granted
    }
}

enum DesktopAccessState: Equatable, Sendable {
    case on
    case off
    case unknown

    init(json: JSONValue?) {
        switch json {
        case let .bool(value):
            self = value ? .on : .off
        case let .object(object):
            if let enabled = object["enabled"]?.bool {
                self = enabled ? .on : .off
            } else if object["state"]?.string == "available", let enabled = object["enabled"]?.bool {
                self = enabled ? .on : .off
            } else {
                self = .unknown
            }
        default:
            self = .unknown
        }
    }

    var isOn: Bool? {
        switch self {
        case .on: return true
        case .off: return false
        case .unknown: return nil
        }
    }
}

struct AgentRowState: Equatable, Sendable {
    let testID: String
    let nameKey: String
    let toggleTestID: String
    let toggleKey: String
    var isEnabled: Bool
    var isInstalled: Bool

    var detailKey: String {
        if testID == "agent-kimi" {
            return isEnabled ? CopyKeys.panelAgentDetailKimiSession : CopyKeys.panelAgentDetailKimiInstalled
        }
        return isEnabled ? CopyKeys.panelAgentDetailRestart : CopyKeys.panelAgentDetailInstalled
    }
}

struct StatusSnapshot: Equatable, Sendable {
    let runtimeVersion: String?
    let status: String?
    let permissions: PermissionSnapshot
    let desktopAccess: DesktopAccessState
    let agents: [AgentRowState]?
    let recordingState: String?
    let updateState: String?

    init(json: JSONValue) {
        runtimeVersion = json["runtime_version"]?.string
        status = json["status"]?.string
        permissions = PermissionSnapshot(json: json["permissions"] ?? json)
        desktopAccess = DesktopAccessState(json: json["desktop_access"])
        agents = StatusSnapshot.agents(from: json["agents"])
        recordingState = json["recording"]?["state"]?.string
        updateState = json["update"]?["state"]?.string
    }

    private struct AgentTemplate {
        let id: String
        let testID: String
        let nameKey: String
        let toggle: String
        let toggleKey: String
    }

    private static let agentTemplates: [AgentTemplate] = [
        AgentTemplate(
            id: "claude", testID: "agent-claude", nameKey: CopyKeys.panelAgentClaude,
            toggle: "toggle-agent-claude", toggleKey: CopyKeys.panelToggleClaude
        ),
        AgentTemplate(
            id: "codex", testID: "agent-codex", nameKey: CopyKeys.panelAgentCodex,
            toggle: "toggle-agent-codex", toggleKey: CopyKeys.panelToggleCodex
        ),
        AgentTemplate(
            id: "gemini", testID: "agent-gemini", nameKey: CopyKeys.panelAgentGemini,
            toggle: "toggle-agent-gemini", toggleKey: CopyKeys.panelToggleGemini
        ),
        AgentTemplate(
            id: "kimi", testID: "agent-kimi", nameKey: CopyKeys.panelAgentKimi,
            toggle: "toggle-agent-kimi", toggleKey: CopyKeys.panelToggleKimi
        ),
    ]

    private static func agents(from json: JSONValue?) -> [AgentRowState]? {
        guard let json else { return nil }
        guard json["state"]?.string == "available", let detected = json["detected"]?.array else {
            if let detected = json["detected"]?.array, detected.isEmpty {
                return []
            }
            return nil
        }
        var rows: [AgentRowState] = []
        for template in agentTemplates {
            guard let entry = detected.first(where: { ($0["id"]?.string ?? "").hasPrefix(template.id) }) else {
                continue
            }
            rows.append(AgentRowState(
                testID: template.testID,
                nameKey: template.nameKey,
                toggleTestID: template.toggle,
                toggleKey: template.toggleKey,
                isEnabled: entry["enabled"]?.bool ?? false,
                isInstalled: entry["installed"]?.bool ?? false
            ))
        }
        return rows
    }
}
