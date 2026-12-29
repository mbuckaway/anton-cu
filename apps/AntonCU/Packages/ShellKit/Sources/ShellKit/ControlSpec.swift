//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

struct ControlSpec: Equatable, Sendable, Identifiable {
    let route: Route
    let testID: String
    let role: String
    let kind: String
    let copyKey: String
    var valueKey: String?
    var valueVariant: Int = 0
    var valueText: String?
    var isEnabled: Bool = true
    var isVisible: Bool = true
    var isOn: Bool?
    var a11yLabelKey: String?

    var a11y: String {
        Route.identifier(route.screenToken, testID)
    }

    var id: String {
        a11y
    }
}

extension Array where Element == ControlSpec {
    func spec(_ testID: String) -> ControlSpec {
        guard let match = first(where: { $0.testID == testID }) else {
            preconditionFailure("missing frozen control \(testID)")
        }
        return match
    }
}

func ctl(
    _ route: Route, _ id: String, _ role: String, _ kind: String, _ key: String,
    v: String? = nil, tag: Int = 0, en: Bool = true, vis: Bool = true,
    on: Bool? = nil, text: String? = nil, a11yLabel: String? = nil
) -> ControlSpec {
    ControlSpec(
        route: route, testID: id, role: role, kind: kind, copyKey: key,
        valueKey: v, valueVariant: tag, valueText: text, isEnabled: en, isVisible: vis, isOn: on,
        a11yLabelKey: a11yLabel
    )
}

func specs(_ packed: String, _ errors: [String] = []) -> [TextSpec] {
    packed.split(whereSeparator: \.isWhitespace).map { TextSpec(String($0)) } + errors.map { TextSpec($0) }
}

struct TextSpec: Equatable, Sendable, Identifiable {
    let copyKey: String
    var variant: Int = 0

    init(_ copyKey: String, variant: Int = 0) {
        self.copyKey = copyKey
        self.variant = variant
    }

    var id: String {
        "\(copyKey)#\(variant)"
    }
}

enum PermissionValue: String, Equatable, Sendable {
    case granted, missing, needsAction, notRequired, optional, unknown

    private static let names: [String: PermissionValue] = [
        "granted": .granted, "ok": .granted, "missing": .missing, "denied": .missing,
        "absent": .needsAction, "needs_action": .needsAction, "needs-action": .needsAction,
        "not_required": .notRequired, "not-required": .notRequired, "optional": .optional,
    ]

    init(json: JSONValue?) {
        if case let .bool(value)? = json {
            self = value ? .granted : .missing
            return
        }
        self = PermissionValue.names[json?.string ?? ""] ?? .unknown
    }

    var copyKey: String? {
        guard self != .unknown else { return nil }
        let suffix = switch self {
        case .needsAction: "needs-action"
        case .notRequired: "not-required"
        default: rawValue
        }
        return "state.permission.\(suffix)"
    }
}

struct PermissionSnapshot: Equatable, Sendable {
    var accessibility: PermissionValue = .unknown
    var screenRecording: PermissionValue = .unknown
    var inputMonitoring: PermissionValue = .unknown
    var fullDiskAccess: PermissionValue = .unknown

    init(json: JSONValue? = nil) {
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
    case on, off, unknown

    init(json: JSONValue?) {
        switch json {
        case let .bool(value)?: self = value ? .on : .off
        case let .object(object)?:
            self = object["enabled"]?.bool.map { $0 ? .on : .off } ?? .unknown
        default: self = .unknown
        }
    }

    var isOn: Bool? {
        self == .unknown ? nil : self == .on
    }
}

struct AgentRowState: Equatable, Sendable {
    let testID: String
    let nameKey: String
    let toggleTestID: String
    let toggleKey: String
    var isEnabled: Bool
    var isInstalled: Bool

    init(id: String, isEnabled: Bool, isInstalled: Bool) {
        testID = "agent-\(id)"
        nameKey = "panel.agent-\(id)"
        toggleTestID = "toggle-agent-\(id)"
        toggleKey = "panel.toggle-\(id)"
        self.isEnabled = isEnabled
        self.isInstalled = isInstalled
    }

    var detailKey: String {
        if testID == "agent-kimi" {
            return isEnabled ? "panel.agent.detail.kimi-session" : "panel.agent.detail.kimi-installed"
        }
        return isEnabled ? "panel.agent.detail.restart" : "panel.agent.detail.installed"
    }
}

struct StatusSnapshot: Equatable, Sendable {
    let runtimeVersion: String?
    let status: String?
    let permissions: PermissionSnapshot
    let desktopAccess: DesktopAccessState
    let agents: [AgentRowState]?
    let recordingState: String?

    init(json: JSONValue) {
        runtimeVersion = json["runtime_version"]?.string
        status = json["status"]?.string
        permissions = PermissionSnapshot(json: json["permissions"] ?? json)
        desktopAccess = DesktopAccessState(json: json["desktop_access"])
        agents = StatusSnapshot.agents(from: json["agents"])
        recordingState = json["recording"]?["state"]?.string
    }

    private static let agentIDs = ["claude", "codex", "gemini", "kimi"]

    private static func agents(from json: JSONValue?) -> [AgentRowState]? {
        guard let json, let detected = json["detected"]?.array,
              json["state"]?.string == "available" || detected.isEmpty else { return nil }
        return agentIDs.compactMap { id in
            detected.first { entry in
                let raw = entry["agent"]?.string ?? entry["id"]?.string ?? ""
                return raw == id || raw.hasPrefix(id)
            }.map { entry in
                AgentRowState(
                    id: id,
                    isEnabled: entry["enabled"]?.bool ?? false,
                    isInstalled: entry["installed"]?.bool ?? true
                )
            }
        }
    }
}
