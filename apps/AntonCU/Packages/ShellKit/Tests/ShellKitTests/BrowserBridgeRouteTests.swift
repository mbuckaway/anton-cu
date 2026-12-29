//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct BrowserBridgeRouteTests {
    private func makeModel(
        state: BrowserBridgeState? = nil, copy: @escaping (String) -> Bool = { _ in true }
    ) -> BrowserBridgeModel {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let client = UDSClient(configuration: configuration)
        return BrowserBridgeModel(client: client, state: state ?? BrowserBridgeModel.resolved(), copy: copy)
    }

    @Test("ui04_browser_bridge_presentation_only")
    func ui04_browser_bridge_presentation_only() throws {
        let model = makeModel()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "04-browser-bridge" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 19)
        #expect(BrowserBridgeModel.resolved() == .notInstalled)
        #expect(model.state == .notInstalled)

        let displayOnly = [
            "install-extension",
            "continue-verification", "pin-extension", "reinstall-extension",
            "retry-connection", "open-advanced-settings",
        ]
        for testID in displayOnly {
            let control = try #require(model.controls.first { $0.testID == testID })
            #expect(control.isEnabled == false)
        }
        #expect(model.controls.first { $0.testID == "choose-chrome" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "choose-edge" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "copy-safari-setup" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "check-updates" }?.isEnabled == true)
        let security = try #require(try CatalogFixture.value(for: "browser-bridge.security-line"))
        #expect(security.contains("No browser bridge"))
        #expect(security.contains("loopback service"))
        #expect(model.texts.map(\.copyKey).contains("browser-bridge.safari-support.subtitle"))
        #expect(model.texts.map(\.copyKey).contains("browser-bridge.safari-support.note"))

        let stepsValue = try #require(try CatalogFixture.value(for: "browser-bridge.safari-steps"))
        let steps = stepsValue.components(separatedBy: " / ")
        #expect(steps.count == 4)
        let joined = steps.joined(separator: "\n")
        #expect(joined.contains("Show features for web developers"))
        #expect(joined.contains("Allow remote automation and external agents"))
        #expect(joined.contains("/usr/bin/safaridriver --mcp"))
        #expect(joined.contains("Cmd+Q"))
        #expect(joined.contains("reopen"))
    }

    @Test("renders each bridge state without enabling a bridge action", arguments: [
        (BrowserBridgeState.notInstalled, "install-extension"),
        (BrowserBridgeState.verifying, "continue-verification"),
        (BrowserBridgeState.connected, "pin-extension"),
        (BrowserBridgeState.failed, "retry-connection"),
    ])
    func rendersState(state: BrowserBridgeState, visibleID: String) async {
        let model = makeModel(state: state)

        #expect(model.controls.count == 19)
        #expect(model.controls.first { $0.testID == visibleID }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "copy-safari-setup" }?.isEnabled == true)
        let active = model.controls.first { $0.testID == "bridge-state-\(state.rawValue)" }
        #expect(active?.isOn == true)
        await model.handle("install-extension")
        await model.handle("choose-chrome")
        #expect(model.selectedBrowser == "chrome")
        #expect(model.state == state)
    }

    @Test("copies the setup steps and reports clipboard failure")
    func copiesSetupSteps() async {
        var copied = ""
        let success = makeModel { text in
            copied = text
            return true
        }
        await success.handle("copy-safari-setup")
        #expect(success.copyState == .copied)
        #expect(!copied.isEmpty)

        let failure = makeModel { _ in false }
        await failure.handle("copy-safari-setup")
        #expect(failure.copyState == .error)
    }

    @Test("performs no file read, poll, websocket or network call")
    func staticPresentationOnly() throws {
        let path = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/BrowserBridgeView.swift"
        let source = try RepoPaths.text(at: path)
        let banned = [
            "FileManager", "contents(atPath", "URL" + "Session", "Web" + "Socket",
            "ws" + "://", "NW" + "Listener", "NW" + "Connection", "Timer",
            "DispatchQueue", "asyncAfter", "installer", "poll",
        ]
        for token in banned {
            #expect(!source.contains(token))
        }
    }
}
