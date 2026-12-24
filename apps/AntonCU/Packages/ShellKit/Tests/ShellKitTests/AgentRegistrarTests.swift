//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import ServiceManagement
@testable import ShellKit
import Testing

private enum FakeRegistrarError: LocalizedError, Equatable, Sendable {
    case registrationFailed

    var errorDescription: String? {
        "Registration failed."
    }
}

private struct PlainRegistrarError: Error, Equatable, Sendable {}

private final class FakeAgentRegistrar: AgentRegistrar, @unchecked Sendable {
    private let lock = NSLock()
    private var registrationStatus: AgentRegistrationStatus
    private var statusAfterRegister: AgentRegistrationStatus?
    private var registerError: (any Error)?
    private var registerCalls = 0
    private var statusCalls = 0

    init(
        status: AgentRegistrationStatus,
        registerError: (any Error)? = nil,
        statusAfterRegister: AgentRegistrationStatus? = nil
    ) {
        registrationStatus = status
        self.registerError = registerError
        self.statusAfterRegister = statusAfterRegister
    }

    var registeredCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return registerCalls
    }

    var statusCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return statusCalls
    }

    func status() -> AgentRegistrationStatus {
        lock.lock()
        defer { lock.unlock() }
        statusCalls += 1
        return registrationStatus
    }

    func register() throws {
        lock.lock()
        registerCalls += 1
        let error = registerError
        let next = statusAfterRegister
        lock.unlock()
        if let error {
            throw error
        }
        if let next {
            lock.lock()
            registrationStatus = next
            lock.unlock()
        }
    }
}

private final class CallCounter: @unchecked Sendable {
    private let lock = NSLock()
    private var calls = 0

    var count: Int {
        lock.lock()
        defer { lock.unlock() }
        return calls
    }

    func increment() {
        lock.lock()
        calls += 1
        lock.unlock()
    }
}

struct AgentRegistrarTests {
    @Test(
        "registers and re-reads the enabled status when the agent is unregistered, including macOS 27 notFound",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func registersWhenUnregistered(status: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status, statusAfterRegister: .enabled)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .registered)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.statusCount == 2)
    }

    @Test(
        "surfaces enabled, registered, approval and failed statuses without registering",
        arguments: [
            (AgentRegistrationStatus.enabled, AgentRegistrationStatus.registered),
            (.registered, .registered),
            (.requiresApproval, .requiresApproval),
            (.failed("Existing failure."), .failed("Existing failure.")),
        ]
    )
    func surfacesNonRegisteredStatus(status: AgentRegistrationStatus, expected: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == expected)
        #expect(registrar.registeredCount == 0)
        #expect(registrar.statusCount == 1)
    }

    @Test(
        "re-reads status after registering and surfaces approval required on the same launch",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func surfacesApprovalRequiredAfterRegister(status: AgentRegistrationStatus) throws {
        let registrar = FakeAgentRegistrar(status: status, statusAfterRegister: .requiresApproval)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .requiresApproval)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.statusCount == 2)
        let key = try #require(AgentLaunchNotice.copyKey(for: outcome))
        #expect(key == AgentLaunchNotice.unregisteredKey)
    }

    @Test(
        "fails when registration does not leave the agent enabled",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func failsWhenPostRegistrationStatusIsNotEnabled(status: AgentRegistrationStatus) {
        let registrar = FakeAgentRegistrar(status: status, statusAfterRegister: .notFound)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .failed(AgentLaunchRegistrar.postRegistrationFailureMessage))
        #expect(registrar.registeredCount == 1)
        #expect(registrar.statusCount == 2)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == AgentLaunchNotice.unregisteredKey)
    }

    @Test(
        "maps every post-registration status to registered, approval, preserved failure or failure",
        arguments: [
            (AgentRegistrationStatus.enabled, AgentRegistrationStatus.registered),
            (.registered, .registered),
            (.requiresApproval, .requiresApproval),
            (.failed("Existing failure."), .failed("Existing failure.")),
            (.notRegistered, .failed(AgentLaunchRegistrar.postRegistrationFailureMessage)),
            (.notFound, .failed(AgentLaunchRegistrar.postRegistrationFailureMessage)),
        ]
    )
    func mapsPostRegistrationStatuses(status: AgentRegistrationStatus, expected: AgentRegistrationStatus) {
        #expect(AgentLaunchRegistrar.mapAfterRegister(status) == expected)
    }

    @Test(
        "preserves the localized registration error in the failed status",
        arguments: [AgentRegistrationStatus.notRegistered, .notFound]
    )
    func registrationFailurePreservesCause(status: AgentRegistrationStatus) throws {
        let registrar = FakeAgentRegistrar(
            status: status,
            registerError: FakeRegistrarError.registrationFailed
        )
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .failed("Registration failed."))
        #expect(registrar.registeredCount == 1)
        #expect(registrar.statusCount == 1)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == AgentLaunchNotice.unregisteredKey)
        let message = try #require(AgentLaunchNotice.message(for: outcome))
        #expect(message == LocalizedCopy.rawValue(for: AgentLaunchNotice.unregisteredKey))
    }

    @Test("falls back to the error description when the registration error is not localized")
    func registrationFailureFallsBackToDescription() {
        let error = PlainRegistrarError()
        let registrar = FakeAgentRegistrar(status: .notRegistered, registerError: error)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .failed(String(describing: error)))
        #expect(registrar.registeredCount == 1)
    }

    @Test(
        "returns no launch-agent notice for healthy enabled or registered statuses",
        arguments: [AgentRegistrationStatus.registered, .enabled]
    )
    func noNoticeWhenHealthy(status: AgentRegistrationStatus) {
        #expect(AgentLaunchNotice.copyKey(for: status) == nil)
        #expect(AgentLaunchNotice.message(for: status) == nil)
    }

    @Test(
        "surfaces every problem outcome through the launch-agent copy key",
        arguments: [
            AgentRegistrationStatus.notRegistered, .requiresApproval, .notFound, .failed("Registration failed."),
        ]
    )
    func nonRegisteredNotice(status: AgentRegistrationStatus) throws {
        let key = try #require(AgentLaunchNotice.copyKey(for: status))
        #expect(key == "state.launch-agent.unregistered")
        let copy = try #require(try CatalogFixture.value(for: key))
        let firstSentence = "The background service is not enabled. "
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

    @Test("maps every ServiceManagement status and treats unknown statuses as failed")
    func mapsServiceManagementStatuses() {
        #expect(ServiceManagementAgentRegistrar.map(.notRegistered) == .notRegistered)
        #expect(ServiceManagementAgentRegistrar.map(.enabled) == .enabled)
        #expect(ServiceManagementAgentRegistrar.map(.requiresApproval) == .requiresApproval)
        #expect(ServiceManagementAgentRegistrar.map(.notFound) == .notFound)
        #expect(
            ServiceManagementAgentRegistrar.mapUnknownStatus()
                == .failed(ServiceManagementAgentRegistrar.unknownStatusMessage)
        )
    }

    @Test("delegates status and register to the ServiceManagement backend seam")
    func delegatesToBackend() throws {
        let counter = CallCounter()
        let registrar = ServiceManagementAgentRegistrar(
            statusProvider: { .requiresApproval },
            registerAction: { counter.increment() }
        )

        #expect(registrar.status() == .requiresApproval)
        try registrar.register()
        #expect(counter.count == 1)
    }
}
