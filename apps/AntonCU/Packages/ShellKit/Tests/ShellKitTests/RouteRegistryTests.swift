//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

struct RouteRegistryTests {
    @Test("ui11_route_stack_heights")
    func ui11_route_stack_heights() throws {
        let fixture = try PanelNavigationFixture.load()
        let routeCases = Route.allCases

        #expect(fixture.schema == 1)
        #expect(fixture.routes.count == 9)
        #expect(fixture.routes.map(\.slug) == routeCases.map(\.slug))
        for (route, entry) in zip(routeCases, fixture.routes) {
            #expect(route.surface.rawValue == entry.surface)
            #expect(Double(route.width) == entry.width)
            #expect(Double(route.height) == entry.height)
            #expect(route.overflows == (entry.scroll ?? false))
            #expect(route.hiddenPixels == (entry.hiddenPx ?? 0))
        }
        var navigation = PanelNavigation()
        navigation.push(.browserBridge)
        #expect(navigation.current.height == CGFloat(fixture.routes[3].height))
        #expect(navigation.current.overflows)
        #expect(navigation.pop() == .dashboard)
        navigation.push(.computerApps)
        navigation.push(.settingsUpdates)
        #expect(navigation.pop() == .computerApps)
        navigation.remember(.computerApps)
        #expect(navigation.rememberedDestination == .computerApps)
    }

    @Test("lists the nine routes in registry order with matching slugs and titles")
    func nineRoutesMatchRegistry() throws {
        let registry = try RegistryFixture.load()

        #expect(Route.allCases.map(\.slug) == registry.screens.map(\.route))
        #expect(Route.allCases.map(\.title) == registry.screens.map(\.title))
        #expect(Route.browserBridge.title == "Browser bridge")
        #expect(Route.dashboard.title == "Menu-bar panel")
        #expect(Route.securityLocalOnly.title == "Security & privacy")
    }

    @Test("maps all 136 registered controls to their frozen accessibility identifiers")
    func allControlIdentifiersMatchHelper() throws {
        let registry = try RegistryFixture.load()
        var count = 0
        for screen in registry.screens {
            let route = try #require(Route.allCases.first { $0.slug == screen.route })
            for control in screen.controls {
                #expect(Route.identifier(route.screenToken, control.testid) == control.a11y)
                #expect(route.identifier(control.testid) == control.a11y)
                count += 1
            }
        }
        #expect(count == 136)
        #expect(registry.version == 2)
    }

    @Test("route 03 carries seven onboarding controls followed by ten guide controls")
    func permissionsOnboardingControlCount() throws {
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "03-permissions-onboarding" })

        #expect(screen.controls.count == 17)
        #expect(screen.controls.map(\.testid) == [
            "onboarding-card", "onboarding-guide", "close-onboarding",
            "onboarding-permission-accessibility", "onboarding-permission-screen-recording",
            "permissions-turned-on", "permissions-finish",
            "guide-close", "settings-accessibility-toggle",
            "guide-step-accessibility", "guide-step-screen-recording", "guide-step-done",
            "guide-hint", "guide-app-drag", "guide-app-choose", "guide-status", "permissions-apply",
        ])
    }

    @Test("route geometry matches the frozen geometry table and route identity")
    func routeGeometryMatchesFrozenTable() {
        let widths: [Route: CGFloat] = [
            .dashboard: 420, .computerApps: 560, .permissionsOnboarding: 430,
            .browserBridge: 560, .agentConnections: 560, .recordingHud: 319,
            .operationPreview: 320, .settingsUpdates: 560, .securityLocalOnly: 560,
        ]
        let heights: [Route: CGFloat] = [
            .dashboard: 736, .computerApps: 714, .permissionsOnboarding: 367,
            .browserBridge: 736, .agentConnections: 736, .recordingHud: 42,
            .operationPreview: 278, .settingsUpdates: 714, .securityLocalOnly: 736,
        ]
        for route in Route.allCases {
            #expect(route.width == widths[route])
            #expect(route.height == heights[route])
        }
        #expect(Route.allCases.filter(\.overflows).map(\.slug) == [
            "01-panel-dashboard", "04-browser-bridge", "05-agent-connections", "09-security-local-only",
        ])
        #expect(Route.allCases.filter(\.isFloating).map(\.slug) == [
            "03-permissions-onboarding", "06-recording-hud", "07-operation-preview",
        ])
        #expect(Route.allCases.filter(\.isPanelRoute).count == 6)
    }

    @Test("spells the accessibility prefix only once, in Route.swift")
    func identifierHelperSingleSource() throws {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        var offenders: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            if text.contains("anton-cu."), file.lastPathComponent != "Route.swift" {
                offenders.append(file.lastPathComponent)
            }
        }
        #expect(offenders.isEmpty)
        let routeSource = try RepoPaths.text(at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift")
        #expect(routeSource.contains("anton-cu."))
        #expect(!routeSource.contains("toggle-theme"))
    }

    @Test("keeps chrome identifiers host-owned and out of the per-screen controls")
    func chromeIdsHostOwned() throws {
        let registry = try RegistryFixture.load()
        let allControlIDs = registry.screens.flatMap { $0.controls.map(\.testid) }
        #expect(!allControlIDs.contains("toggle-theme"))
        #expect(allControlIDs.allSatisfy { !$0.hasPrefix("chrome.") })
        let appSource = try RepoPaths.text(at: "apps/AntonCU/Sources/AntonCU/StatusItem.swift")
        #expect(appSource.contains("chrome.status-item"))
        #expect(!appSource.contains("NSMenu("))
    }

    @Test("CopyKeys.all names every key in the app string catalog")
    func copyKeysCoverCatalog() throws {
        let catalogKeys = try CatalogFixture.allKeys()

        #expect(Set(CopyKeys.all) == Set(catalogKeys))
        #expect(CopyKeys.all.count == 312)
    }

    @Test("registers the Quit entry point as the last dashboard control with a spoken label")
    @MainActor
    func quitEntryPointRegistered() throws {
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "01-panel-dashboard" })
        let quit = try #require(screen.controls.first { $0.testid == "quit" })
        #expect(quit.id == "panel-dashboard.quit")
        #expect(quit.a11y == "anton-cu.panel-dashboard.quit")
        #expect(quit.role == "button")
        #expect(quit.kind == "button")
        #expect(quit.action == "host:quit")
        #expect(quit.copyKey == "panel.quit")
        #expect(screen.controls.last?.testid == "quit")

        let configuration = UDSClientConfiguration(socketPath: "/tmp/quit.sock", tokenPath: "/tmp/quit.token")
        let model = DashboardModel(client: UDSClient(configuration: configuration))
        let control = try #require(model.controls.first { $0.testID == "quit" })
        #expect(model.controls.last?.testID == "quit")
        #expect(control.a11y == "anton-cu.panel-dashboard.quit")
        #expect(control.role == quit.role)
        #expect(control.kind == quit.kind)
        #expect(control.copyKey == quit.copyKey)
        let labelKey = try #require(control.a11yLabelKey)
        let label = try #require(try CatalogFixture.value(for: labelKey))
        #expect(label == "Quit Anton-CU")
        #expect(!label.contains("anton-cu"))
        #expect(!label.contains("panel-dashboard"))
        #expect(!label.contains(control.a11y))
    }
}
