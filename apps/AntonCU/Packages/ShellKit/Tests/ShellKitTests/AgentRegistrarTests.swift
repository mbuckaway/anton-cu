//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import ServiceManagement
@testable import ShellKit
import Testing

private enum FakeRegistrarError: Error, Equatable, Sendable {
    case registrationFailed
}

private final class FakeAgentRegistrar: AgentRegistrar, @unchecked Sendable {
    private let lock = NSLock()
    private var registrationStatus: AgentRegistrationStatus
    private var registerError: FakeRegistrarError?
    private var registerCalls = 0
    private var kickstartCalls = 0

    init(status: AgentRegistrationStatus, registerError: FakeRegistrarError? = nil) {
        registrationStatus = status
        self.registerError = registerError
    }

    var registeredCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return registerCalls
    }

    var kickstartCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return kickstartCalls
    }

    func status() -> AgentRegistrationStatus {
        lock.lock()
        defer { lock.unlock() }
        return registrationStatus
    }

    func register() throws {
        lock.lock()
        registerCalls += 1
        let error = registerError
        lock.unlock()
        if let error {
            throw error
        }
    }

    func kickstart() {
        lock.lock()
        kickstartCalls += 1
        lock.unlock()
    }
}

struct AgentRegistrarTests {
    @Test("registers and kickstarts when the agent is not registered")
    func registersWhenNotRegistered() {
        let registrar = FakeAgentRegistrar(status: .notRegistered)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let registered = bootstrap.registerOnLaunch()

        #expect(registered == true)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.kickstartCount == 1)
    }

    @Test(
        "skips registration when the agent is enabled, requires approval or is not found",
        arguments: [AgentRegistrationStatus.enabled, .requiresApproval, .notFound]
    )
    func skipsWhenAlreadyRegistered(status: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let registered = bootstrap.registerOnLaunch()

        #expect(registered == false)
        #expect(registrar.registeredCount == 0)
        #expect(registrar.kickstartCount == 0)
    }

    @Test("does not kickstart when registration fails")
    func registrationFailureSkipsKickstart() {
        let registrar = FakeAgentRegistrar(status: .notRegistered, registerError: .registrationFailed)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let registered = bootstrap.registerOnLaunch()

        #expect(registered == false)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.kickstartCount == 0)
    }

    @Test("uses the bundled launch-agent plist name with SMAppService")
    func serviceManagementPlistName() throws {
        #expect(ServiceManagementAgentRegistrar.plistName == "io.github.mbuckaway.anton-cu.service.plist")
        let source = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/AgentRegistrar.swift"
        )
        #expect(source.contains("SMAppService.agent(plistName:"))
        #expect(source.contains(".service.plist"))
        _ = ServiceManagementAgentRegistrar()
    }

    @Test("maps every ServiceManagement status to the agent registration status")
    func mapsServiceManagementStatuses() {
        #expect(ServiceManagementAgentRegistrar.map(.notRegistered) == .notRegistered)
        #expect(ServiceManagementAgentRegistrar.map(.enabled) == .enabled)
        #expect(ServiceManagementAgentRegistrar.map(.requiresApproval) == .requiresApproval)
        #expect(ServiceManagementAgentRegistrar.map(.notFound) == .notFound)
    }

    @Test("delegates status and register to the ServiceManagement backend seam")
    func delegatesToBackend() throws {
        let registrar = ServiceManagementAgentRegistrar(
            statusProvider: { .requiresApproval },
            registerAction: {}
        )

        #expect(registrar.status() == .requiresApproval)
        try registrar.register()
        registrar.kickstart()
    }
}
