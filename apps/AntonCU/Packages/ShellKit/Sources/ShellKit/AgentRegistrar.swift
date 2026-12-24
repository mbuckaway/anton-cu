//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import ServiceManagement

public enum AgentRegistrationStatus: Equatable, Sendable {
    case notRegistered
    case enabled
    case requiresApproval
    case notFound
    case registered
    case failed(String)
}

public protocol AgentRegistrar: Sendable {
    func status() -> AgentRegistrationStatus
    func register() throws
}

public struct ServiceManagementAgentRegistrar: AgentRegistrar {
    public static let plistName = "io.github.mbuckaway.anton-cu" + ".service.plist"
    static let unknownStatusMessage = "Unrecognized launch-agent status."

    private let statusProvider: @Sendable () -> AgentRegistrationStatus
    private let registerAction: @Sendable () throws -> Void

    public init() {
        self.init(
            statusProvider: {
                Self.map(SMAppService.agent(plistName: Self.plistName).status)
            },
            registerAction: {
                try SMAppService.agent(plistName: Self.plistName).register()
            }
        )
    }

    init(
        statusProvider: @escaping @Sendable () -> AgentRegistrationStatus,
        registerAction: @escaping @Sendable () throws -> Void
    ) {
        self.statusProvider = statusProvider
        self.registerAction = registerAction
    }

    public func status() -> AgentRegistrationStatus {
        statusProvider()
    }

    public func register() throws {
        try registerAction()
    }

    static func map(_ status: SMAppService.Status) -> AgentRegistrationStatus {
        switch status {
        case .notRegistered:
            return .notRegistered
        case .enabled:
            return .enabled
        case .requiresApproval:
            return .requiresApproval
        case .notFound:
            return .notFound
        @unknown default:
            return mapUnknownStatus()
        }
    }

    static func mapUnknownStatus() -> AgentRegistrationStatus {
        .failed(unknownStatusMessage)
    }
}

public struct AgentLaunchRegistrar {
    static let postRegistrationFailureMessage = "Launch agent did not become enabled after registration."

    private let registrar: any AgentRegistrar

    public init(registrar: any AgentRegistrar = ServiceManagementAgentRegistrar()) {
        self.registrar = registrar
    }

    public func registerOnLaunch() -> AgentRegistrationStatus {
        let current = registrar.status()
        switch current {
        case .notRegistered, .notFound:
            // macOS 27 reports .notFound for a never-registered agent, so both states need register().
            do {
                try registrar.register()
            } catch {
                return .failed(Self.failureMessage(for: error))
            }
            // SMAppService.register starts the RunAtLoad agent; no separate kickstart is needed.
            // Re-read the real status so a register that lands in .requiresApproval is surfaced now.
            return Self.mapAfterRegister(registrar.status())
        case .enabled, .registered:
            return .registered
        case .requiresApproval, .failed:
            return current
        }
    }

    static func mapAfterRegister(_ status: AgentRegistrationStatus) -> AgentRegistrationStatus {
        switch status {
        case .enabled, .registered:
            return .registered
        case .requiresApproval:
            return .requiresApproval
        case let .failed(message):
            return .failed(message)
        case .notRegistered, .notFound:
            return .failed(postRegistrationFailureMessage)
        }
    }

    static func failureMessage(for error: any Error) -> String {
        if let localized = error as? any LocalizedError, let description = localized.errorDescription {
            return description
        }
        return String(describing: error)
    }
}

public enum AgentLaunchNotice {
    public static let unregisteredKey = "state.launch-agent.unregistered"

    public static func copyKey(for status: AgentRegistrationStatus) -> String? {
        switch status {
        case .enabled, .registered:
            return nil
        case .notRegistered, .requiresApproval, .notFound, .failed:
            return unregisteredKey
        }
    }

    public static func message(for status: AgentRegistrationStatus) -> String? {
        guard let key = copyKey(for: status) else { return nil }
        return LocalizedCopy.rawValue(for: key)
    }
}
