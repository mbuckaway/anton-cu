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
}

public protocol AgentRegistrar: Sendable {
    func status() -> AgentRegistrationStatus
    func register() throws
    func kickstart()
}

public extension AgentRegistrar {
    func kickstart() {}
}

public struct ServiceManagementAgentRegistrar: AgentRegistrar {
    public static let plistName = "io.github.mbuckaway.anton-cu" + ".service.plist"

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
            return .notFound
        }
    }
}

public struct AgentLaunchRegistrar {
    private let registrar: any AgentRegistrar

    public init(registrar: any AgentRegistrar = ServiceManagementAgentRegistrar()) {
        self.registrar = registrar
    }

    @discardableResult
    public func registerOnLaunch() -> Bool {
        guard registrar.status() == .notRegistered else { return false }
        do {
            try registrar.register()
        } catch {
            return false
        }
        registrar.kickstart()
        return true
    }
}
