//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct BrowserBridgeRouteTests {
    private func makeModel(
        state: BrowserBridgeState? = nil,
        openSafari: @escaping () -> Void = {},
        copy: @escaping (String) -> Bool = { _ in true }
    ) -> BrowserBridgeModel {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let client = UDSClient(configuration: configuration)
        return BrowserBridgeModel(
            client: client, state: state ?? BrowserBridgeModel.resolved(),
            openSafari: openSafari, copy: copy
        )
    }

    @Test("ui04_browser_bridge_presentation_only")
    func ui04_browser_bridge_presentation_only() throws {
        let model = makeModel()

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "04-browser-bridge" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 22)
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
        #expect(model.controls.first { $0.testID == "open-safari-settings" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "copy-safari-setup" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "copy-safaridriver-enable" }?.isEnabled == true)
        #expect(model.controls.first { $0.testID == "check-updates" }?.isEnabled == true)
        let security = try #require(try CatalogFixture.value(for: "browser-bridge.security-line"))
        #expect(security.contains("No browser bridge"))
        #expect(security.contains("loopback service"))
        #expect(model.texts.map(\.copyKey).contains("browser-bridge.safari-support.subtitle"))
        #expect(model.texts.map(\.copyKey).contains("browser-bridge.safari-support.note"))
        #expect(model.texts.map(\.copyKey).contains("browser-bridge.safari-driver-optional"))

        let ids = model.controls.map(\.testID)
        let stepsIndex = try #require(ids.firstIndex(of: "safari-setup-steps"))
        #expect(Array(ids[(stepsIndex + 1)...].prefix(4)) == [
            "open-safari-settings", "copy-safari-setup", "safari-driver-optional", "copy-safaridriver-enable",
        ])
        let optional = try #require(model.controls.first { $0.testID == "safari-driver-optional" })
        #expect(optional.role == "status")
        #expect(optional.kind == "text")
        #expect(optional.copyKey == "browser-bridge.safari-driver-optional")
    }

    @Test("safari setup steps copy formats five newline-separated steps")
    func safariSetupStepsCopy() throws {
        let stepsValue = try #require(try CatalogFixture.value(for: "browser-bridge.safari-steps"))
        let steps = stepsValue.components(separatedBy: " / ")
        #expect(steps.count == 5)
        let joined = BrowserBridgeModel.setupStepsText(stepsValue)
        let lines = joined.components(separatedBy: "\n")
        #expect(lines.count == 5)
        #expect(!joined.contains(" / "))
        #expect(joined.contains("Show features for web developers"))
        #expect(joined.contains("Allow remote automation and external agents"))
        #expect(joined.contains("/usr/bin/safaridriver --mcp"))
        #expect(joined.contains("Cmd+Q"))
        #expect(joined.contains("reopen"))
        #expect(joined.contains("/usr/bin/safaridriver --enable"))
    }

    @Test("renders each bridge state without enabling a bridge action", arguments: [
        (BrowserBridgeState.notInstalled, "install-extension"),
        (BrowserBridgeState.verifying, "continue-verification"),
        (BrowserBridgeState.connected, "pin-extension"),
        (BrowserBridgeState.failed, "retry-connection"),
    ])
    func rendersState(state: BrowserBridgeState, visibleID: String) async {
        let model = makeModel(state: state)

        #expect(model.controls.count == 22)
        #expect(model.controls.first { $0.testID == visibleID }?.isVisible == true)
        #expect(model.controls.first { $0.testID == "copy-safari-setup" }?.isEnabled == true)
        let active = model.controls.first { $0.testID == "bridge-state-\(state.rawValue)" }
        #expect(active?.isOn == true)
        await model.handle("install-extension")
        await model.handle("choose-chrome")
        #expect(model.selectedBrowser == "chrome")
        #expect(model.state == state)
    }

    @Test("copies the setup steps as newline-separated lines and reports clipboard failure")
    func copiesSetupSteps() async throws {
        var copied = ""
        let success = makeModel(copy: { text in
            copied = text
            return true
        })
        await success.handle("copy-safari-setup")
        #expect(success.copyState == .copied)
        #expect(!copied.isEmpty)
        let raw = LocalizedCopy.rawValue(for: "browser-bridge.safari-steps")
        #expect(copied == BrowserBridgeModel.setupStepsText(raw))
        #expect(!copied.contains(" / "))
        let setupCopy = try #require(success.controls.first { $0.testID == "copy-safari-setup" })
        #expect(setupCopy.valueVariant == 1)

        let failure = makeModel(copy: { _ in false })
        await failure.handle("copy-safari-setup")
        #expect(failure.copyState == .error)
        #expect(failure.controls.first { $0.testID == "copy-safari-setup" }?.valueVariant == 0)
    }

    @Test("copies only the literal safaridriver enable command")
    func copiesSafariDriverEnable() async {
        var copied = ""
        let success = makeModel(copy: { text in
            copied = text
            return true
        })
        await success.handle("copy-safaridriver-enable")
        #expect(copied == "/usr/bin/safaridriver --enable")
        #expect(success.safariDriverCopyState == .copied)
        #expect(success.controls.first { $0.testID == "copy-safaridriver-enable" }?.valueVariant == 1)
        #expect(success.copyState == .idle)

        let failure = makeModel(copy: { _ in false })
        await failure.handle("copy-safaridriver-enable")
        #expect(failure.safariDriverCopyState == .error)
        #expect(failure.controls.first { $0.testID == "copy-safaridriver-enable" }?.valueVariant == 0)
    }

    @Test("Open Safari Settings opens Safari through the host action")
    func openSafariSettingsOpensSafari() async {
        var opened = 0
        let model = makeModel(openSafari: { opened += 1 })
        await model.handle("open-safari-settings")
        #expect(opened == 1)
        #expect(model.state == .notInstalled)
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
        for token in ["Terminal", "NSAppleScript", "launchApplication", "open -a", "Process("] {
            #expect(!source.contains(token))
        }
    }
}
