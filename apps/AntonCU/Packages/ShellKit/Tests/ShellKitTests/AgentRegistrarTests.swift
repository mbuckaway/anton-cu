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
    @Test(
        "registers and kickstarts when the agent is unregistered, including macOS 27 notFound",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func registersWhenUnregistered(status: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .registered)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.kickstartCount == 1)
    }

    @Test(
        "surfaces enabled, registered, approval and failed statuses without registering or kickstarting",
        arguments: [
            (AgentRegistrationStatus.enabled, AgentRegistrationStatus.registered),
            (.registered, .registered),
            (.requiresApproval, .requiresApproval),
            (.failed, .failed),
        ]
    )
    func surfacesNonRegisteredStatus(status: AgentRegistrationStatus, expected: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == expected)
        #expect(registrar.registeredCount == 0)
        #expect(registrar.kickstartCount == 0)
    }

    @Test(
        "returns failed and surfaces the notice without kickstarting when registration throws",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func registrationFailureSkipsKickstart(status: AgentRegistrationStatus) throws {
        let registrar = FakeAgentRegistrar(status: status, registerError: .registrationFailed)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .failed)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.kickstartCount == 0)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == AgentLaunchNotice.unregisteredKey)
        let message = try #require(AgentLaunchNotice.message(for: outcome))
        #expect(message == LocalizedCopy.rawValue(for: AgentLaunchNotice.unregisteredKey))
    }

    @Test("returns no launch-agent notice when registration succeeded")
    func noNoticeWhenRegistered() {
        #expect(AgentLaunchNotice.copyKey(for: .registered) == nil)
        #expect(AgentLaunchNotice.message(for: .registered) == nil)
    }

    @Test(
        "surfaces every non-registered outcome through the launch-agent copy key",
        arguments: [AgentRegistrationStatus.requiresApproval, .notFound, .failed]
    )
    func nonRegisteredNotice(status: AgentRegistrationStatus) throws {
        let key = try #require(AgentLaunchNotice.copyKey(for: status))
        #expect(key == "state.launch-agent.unregistered")
        let copy = try #require(try CatalogFixture.value(for: key))
        let firstSentence = "The background service is not registered. "
        let secondSentence = "Allow Anton-CU in Login Items & Extensions, then reopen the app."
        #expect(copy == firstSentence + secondSentence)
        #expect(AgentLaunchNotice.message(for: status) == LocalizedCopy.rawValue(for: key))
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
