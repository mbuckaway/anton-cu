//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import ShellKit
import Testing

private final class ProbeAgentRegistrar: AgentRegistrar, @unchecked Sendable {
    private let lock = NSLock()
    private var registrationStatus: AgentRegistrationStatus
    private var statusAfterRegister: AgentRegistrationStatus
    private var registerCalls = 0

    init(status: AgentRegistrationStatus, statusAfterRegister: AgentRegistrationStatus = .enabled) {
        registrationStatus = status
        self.statusAfterRegister = statusAfterRegister
    }

    var registeredCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return registerCalls
    }

    func status() -> AgentRegistrationStatus {
        lock.lock()
        defer { lock.unlock() }
        return registrationStatus
    }

    func register() throws {
        lock.lock()
        registerCalls += 1
        registrationStatus = statusAfterRegister
        lock.unlock()
    }
}

private enum Repo {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        while url.path != "/" {
            let marker = url.appendingPathComponent("docs/ui-control-registry.json")
            if FileManager.default.fileExists(atPath: marker.path) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func text(_ relativePath: String, file: String = #filePath) throws -> String {
        try String(contentsOf: root(file: file).appendingPathComponent(relativePath), encoding: .utf8)
    }
}

struct AppShellTests {
    @Test("app entry uses an AppKit status item and panel host with the accessory policy")
    func appEntryShape() throws {
        let source = try Repo.text("apps/AntonCU/Sources/AntonCU/App.swift")
        let statusItem = try Repo.text("apps/AntonCU/Sources/AntonCU/StatusItem.swift")

        #expect(source.contains("@main"))
        #expect(source.contains("PanelHostController"))
        #expect(source.contains("StatusItemController"))
        #expect(source.contains("setActivationPolicy(.accessory)"))
        #expect(!source.contains("MenuBarExtra"))
        #expect(!source.contains("NSMenu"))
        #expect(statusItem.contains("NSStatusBar.system.statusItem"))
        #expect(!statusItem.contains("NSMenu"))
        #expect(statusItem.contains("AntonMarkAsset.templateImage"))
        #expect(!statusItem.contains("setIcon"))
        #expect(!source.contains("onMenuBarIconChanged"))
    }

    @Test("strings catalog key set equals the copy deck key set")
    func catalogMatchesDeck() throws {
        let deck = try Repo.text("docs/ui/UI-COPY-DECK.md")
        var deckKeys = Set<String>()
        for line in deck.split(separator: "\n") where line.hasPrefix("| `") {
            var scalars = line.dropFirst(2)
            guard scalars.first == "`" else { continue }
            scalars = scalars.dropFirst()
            let key = scalars.prefix { $0.isLetter || $0.isNumber || $0 == "." || $0 == "-" }
            if !key.isEmpty, scalars.dropFirst(key.count).hasPrefix("`"), key.contains(".") {
                deckKeys.insert(String(key))
            }
        }
        let pieces = deck.components(separatedBy: "`")
        for index in stride(from: 1, to: pieces.count, by: 2) {
            let token = pieces[index]
            guard token.hasPrefix("error.") else { continue }
            let suffix = token.dropFirst("error.".count)
            let allowed = suffix.allSatisfy { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "." || $0 == "-" }
            if !suffix.isEmpty, allowed {
                deckKeys.insert(token)
            }
        }
        let catalogData = try Repo.root().appendingPathComponent(
            "apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings"
        ).pipe { try Data(contentsOf: $0) }
        let object = try JSONSerialization.jsonObject(with: catalogData) as? [String: Any]
        let strings = object?["strings"] as? [String: Any]
        let catalogKeys = Set(strings?.keys.map { $0 } ?? [])

        let retiredDeckKeys = Set(["settings.menu-bar-icon"])
        #expect(deckKeys.subtracting(retiredDeckKeys) == catalogKeys)
        #expect(catalogKeys.count == 312)
        #expect(object?["sourceLanguage"] as? String == "en")
    }

    @Test("app retains the permission guide panel controller and exposes the guide hook")
    func appRetainsPermissionGuideController() throws {
        let source = try Repo.text("apps/AntonCU/Sources/AntonCU/App.swift")

        #expect(source.contains("private var permissionGuideController: PermissionGuidePanelController?"))
        #expect(source.contains("PermissionGuidePanelController(presenter: presenter)"))
        #expect(source.contains("openPermissionGuide()"))
    }

    @Test("app launch registers the bundled launch agent through the ShellKit registrar")
    func firstLaunchRegistersAgent() throws {
        let source = try Repo.text("apps/AntonCU/Sources/AntonCU/App.swift")

        #expect(source.contains("AgentLaunchRegistrar"))
        #expect(source.contains("registerOnLaunch()"))
    }

    @Test("surfaces a non-registered launch-agent outcome with a log and hands it to the panel")
    func launchAgentFailureSurfaced() throws {
        let source = try Repo.text("apps/AntonCU/Sources/AntonCU/App.swift")

        #expect(source.contains("private(set) var launchAgentStatus: AgentRegistrationStatus?"))
        #expect(!source.contains("launchAgentStatus: AgentRegistrationStatus = .registered"))
        #expect(source.contains("let launchStatus = launchRegistrar.registerOnLaunch()"))
        #expect(source.contains("launchAgentStatus = launchStatus"))
        #expect(source.contains("presenter.setLaunchAgentStatus(launchStatus)"))
        #expect(source.contains("if let message = AgentLaunchNotice.message(for: launchStatus)"))
        #expect(source.contains("logger.error("))
    }

    @Test("fresh install reaches SMAppService enabled and returns no launch-agent notice")
    func freshInstallLaunchRegistersAgent() {
        let registrar = ProbeAgentRegistrar(status: .notFound)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .registered)
        #expect(registrar.registeredCount == 1)
        #expect(registrar.status() == .enabled)
        #expect(AgentLaunchNotice.message(for: outcome) == nil)
    }

    @Test("register landing in approval required is surfaced on the same launch")
    func approvalRequiredAfterRegisterSurfaced() {
        let registrar = ProbeAgentRegistrar(status: .notFound, statusAfterRegister: .requiresApproval)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .requiresApproval)
        #expect(registrar.registeredCount == 1)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == AgentLaunchNotice.unregisteredKey)
    }

    @Test("enabled launch agent is silent and never registers")
    func enabledLaunchAgentSilent() {
        let registrar = ProbeAgentRegistrar(status: .enabled)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .registered)
        #expect(registrar.registeredCount == 0)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == nil)
        #expect(AgentLaunchNotice.message(for: outcome) == nil)
    }

    @Test("approval-required launch agent never registers and is surfaced")
    func approvalRequiredLaunchAgentSurfaced() {
        let registrar = ProbeAgentRegistrar(status: .requiresApproval)
        let bootstrap = AgentLaunchRegistrar(registrar: registrar)

        let outcome = bootstrap.registerOnLaunch()

        #expect(outcome == .requiresApproval)
        #expect(registrar.registeredCount == 0)
        #expect(AgentLaunchNotice.copyKey(for: outcome) == AgentLaunchNotice.unregisteredKey)
    }

    @Test("XcodeGen manifest declares the O-14 layout facts")
    func projectManifestFacts() throws {
        let manifest = try Repo.text("apps/AntonCU/project.yml")

        #expect(manifest.contains("path: Packages/ShellKit"))
        #expect(manifest.contains("buildPhase:"))
        #expect(manifest.contains("destination: wrapper"))
        #expect(manifest.contains("subpath: Contents/Library/LaunchAgents"))
        #expect(manifest.contains("LaunchAgents/"))
        #expect(manifest.contains("MARKETING_VERSION"))
        #expect(manifest.contains("CURRENT_PROJECT_VERSION"))
        #expect(manifest.contains("ENABLE_USER_SCRIPT_SANDBOXING: NO"))
        #expect(manifest.contains("basedOnDependencyAnalysis: false"))
        #expect(manifest.contains("cd \"$SRCROOT/../..\""))
        #expect(manifest.contains("cargo build --release --locked --target aarch64-apple-darwin --workspace"))
        #expect(!manifest.contains("CODE_SIGNING_ALLOWED"))
        #expect(manifest.contains("CFBundleDevelopmentRegion: en"))
        #expect(!manifest.contains("CFBundleLocalizations"))
        #expect(manifest.contains("LSUIElement: true"))
        let testsTarget = manifest.components(separatedBy: "AntonCUTests:").last ?? ""
        #expect(testsTarget.contains("- target: AntonCU"))
        #expect(testsTarget.contains("- package: ShellKit"))
        let scheme = manifest.components(separatedBy: "scheme:").last?
            .components(separatedBy: "AntonCUTests:").first ?? ""
        #expect(scheme.contains("testTargets:"))
        #expect(scheme.contains("- AntonCUTests"))
        #expect(scheme.contains("- package: ShellKit/ShellKitTests"))
    }
}

private extension URL {
    func pipe<T>(_ body: (URL) throws -> T) rethrows -> T {
        try body(self)
    }
}
