//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct RegistryDriftTests {
    @Test("every route control set matches the generated registry exactly")
    func controlsMatchRegistryExactly() throws {
        let registry = try RegistryFixture.load()
        #expect(registry.version == 2)
        #expect(registry.screens.count == 9)
        #expect(Route.allCases.map(\.slug) == registry.screens.map(\.route))
        #expect(Route.allCases.map(\.title) == registry.screens.map(\.title))
        #expect(Route.browserBridge.title == "Browser bridge")
        var total = 0
        for (route, screen) in zip(Route.allCases, registry.screens) {
            let controls = RouteControls.controls(for: route)
            #expect(controls.map(\.a11y) == screen.controls.map(\.a11y))
            #expect(Set(controls.map(\.a11y)) == Set(screen.controls.map(\.a11y)))
            #expect(controls.map(\.role) == screen.controls.map(\.role))
            #expect(controls.map(\.copyKey) == screen.controls.map(\.copyKey))
            total += controls.count
        }
        #expect(total == 136)
        let onboarding = try #require(registry.screens.first { $0.route == "03-permissions-onboarding" })
        #expect(onboarding.controls.count == 17)
    }

    @Test("a renamed or added id cannot match the registry")
    func driftDetectorCatchesChanges() throws {
        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "01-panel-dashboard" })
        let controls = RouteControls.controls(for: .dashboard)
        let renamed = controls.map { control in
            control.testID == "security-line"
                ? ControlSpec(
                    route: .dashboard, testID: "renamed-line", role: control.role,
                    kind: control.kind, copyKey: control.copyKey
                )
                : control
        }
        #expect(renamed.map(\.a11y) != screen.controls.map(\.a11y))
        let added = controls + [ControlSpec(
            route: .dashboard, testID: "invented", role: "button", kind: "button", copyKey: "panel.dashboard"
        )]
        #expect(added.count != screen.controls.count)
    }
}
