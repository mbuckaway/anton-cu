//
import AppKit
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import SwiftUI
import Testing

@MainActor
struct CopyViewsContractTests {
    @Test("filters invisible controls out of the rendered list")
    func hiddenControlsFiltered() throws {
        let source = try RepoPaths.text(at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/CopyViews.swift")
        #expect(source.contains(#"ForEach(controls.filter(\.isVisible))"#))

        let suite = "io.github.mbuckaway.anton-cu.copyviews.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite) ?? .standard
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let english = SettingsModel(
            client: UDSClient(configuration: configuration), defaults: defaults, availableLocalizations: ["en"]
        )
        let bilingual = SettingsModel(
            client: UDSClient(configuration: configuration), defaults: defaults, availableLocalizations: ["en", "fr"]
        )
        #expect(english.controls.first { $0.testID == "choose-language" }?.isVisible == false)
        #expect(bilingual.controls.first { $0.testID == "choose-language" }?.isVisible == true)
        let golden = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Tests/__Snapshots__/08-settings-updates.txt"
        )
        #expect(!golden.contains("choose-language"))
    }

    @Test("renders every control row kind in the controls list")
    @MainActor
    func rendersControlsListKinds() {
        _ = NSApplication.shared
        let controls = [
            ctl(.dashboard, "button", "button", "button", "panel.dashboard"),
            ctl(.dashboard, "link", "link", "link", "panel.open-settings", a11yLabel: "panel.quit"),
            ctl(.dashboard, "icon", "button", "icon-button", "panel.quit"),
            ctl(.dashboard, "switch", "switch", "switch", "state.switch.on", on: true),
            ctl(.dashboard, "status", "status", "status-row", "panel.permissions.summary",
                v: "state.update.available", text: "value"),
            ctl(.dashboard, "hidden", "button", "button", "panel.quit", vis: false),
        ]
        let hosting = NSHostingView(rootView: ControlsListView(
            controls: controls,
            texts: [TextSpec("panel.dashboard")],
            onAction: { _ in }
        ))
        hosting.frame = NSRect(x: 0, y: 0, width: 420, height: 420)
        hosting.layoutSubtreeIfNeeded()

        #expect(hosting.fittingSize.width > 0)
        #expect(hosting.fittingSize.height > 0)
    }

    @Test("renders role button rows as Buttons and disables all control rows")
    func buttonRoleRowsAndDisabled() throws {
        let source = try RepoPaths.text(at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/CopyViews.swift")
        #expect(source.contains(#"spec.role == "button""#))
        #expect(source.contains(".disabled(!spec.isEnabled)"))
        #expect(source.contains("VariantCopyText(key: spec.copyKey, variant: spec.valueVariant)"))

        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let client = UDSClient(configuration: configuration)
        let bundle = URL(fileURLWithPath: "/opt/AntonCU.app")
        let agent = AgentConnectionsModel(client: client, bundleURL: bundle) { _ in true }
        let rowButton = try #require(agent.controls.first { $0.testID == "toggle-agent-claude" })
        #expect(rowButton.role == "button")
        #expect(rowButton.kind == "row")

        let guide = PermissionGuideModel(client: client)
        guide.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: PermissionSnapshot()
        )
        let guideButton = try #require(guide.controls.first { $0.testID == "settings-accessibility-toggle" })
        #expect(guideButton.role == "button")
        #expect(guideButton.kind == "row")
    }
}
