//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum BrowserBridgeState: String, Equatable, Sendable {
    case notInstalled = "not-installed"
    case verifying
    case connected
    case failed
}

@MainActor
@Observable
final class BrowserBridgeModel {
    private let client: UDSClient
    private let copy: (String) -> Bool
    private(set) var state: BrowserBridgeState
    private(set) var copyState: CopyOutcome = .idle
    private(set) var selectedBrowser: String?

    init(
        client: UDSClient, state: BrowserBridgeState = BrowserBridgeModel.resolved(),
        copy: @escaping (String) -> Bool = PasteboardWriter.copy
    ) {
        self.client = client
        self.state = state
        self.copy = copy
    }

    static func resolved() -> BrowserBridgeState {
        .notInstalled
    }

    func handle(_ testID: String) async {
        switch testID {
        case "copy-safari-setup":
            let raw = Bundle.main.localizedString(forKey: "browser-bridge.safari-steps", value: "", table: nil)
            copyState = copy(raw) ? .copied : .error
        case "check-updates":
            _ = try? await client.admin(op: "update.check", args: nil)
        default:
            break
        }
    }

    var texts: [TextSpec] {
        [
            "browser-bridge.subtitle", "browser-bridge.segment.a11y", "browser-bridge.safari-support.subtitle",
            "browser-bridge.safari-support.badge", "browser-bridge.safari-support.note",
            "browser-bridge.safari-support.isolation", "browser-bridge.section.advanced",
            "browser-bridge.address.help", "browser-bridge.security-line", "state.bridge.presentation",
        ].map { TextSpec($0) }
    }

    var controls: [ControlSpec] {
        let r = Route.browserBridge
        let notInstalled = state == .notInstalled
        let verifying = state == .verifying
        let connected = state == .connected
        let failed = state == .failed
        return [
            ctl(r, "browser-bridge", "group", "panel", "browser-bridge.title"),
            ctl(r, "bridge-state-not-installed", "status", "segment", "browser-bridge.state.not-installed",
                on: notInstalled),
            ctl(r, "bridge-state-verifying", "status", "segment", "browser-bridge.state.verifying", on: verifying),
            ctl(r, "bridge-state-connected", "status", "segment", "browser-bridge.state.connected", on: connected),
            ctl(r, "bridge-state-failed", "status", "segment", "browser-bridge.state.failed", on: failed),
            ctl(r, "choose-chrome", "button", "button", "browser-bridge.choose-chrome", en: false),
            ctl(r, "choose-edge", "button", "button", "browser-bridge.choose-edge", en: false),
            ctl(r, "install-extension", "button", "button", "browser-bridge.install", en: false, vis: notInstalled),
            ctl(r, "safari-support", "status", "card", "browser-bridge.safari-support"),
            ctl(r, "safari-setup-steps", "list", "list", "browser-bridge.safari-steps"),
            ctl(r, "copy-safari-setup", "button", "button", "browser-bridge.copy-safari",
                tag: copyState == .copied ? 1 : 0),
            ctl(r, "continue-verification", "button", "button", "browser-bridge.continue", en: false, vis: verifying),
            ctl(r, "pin-extension", "button", "button", "browser-bridge.pin", en: false, vis: connected),
            ctl(r, "reinstall-extension", "button", "button", "browser-bridge.reinstall", en: false, vis: failed),
            ctl(r, "retry-connection", "button", "button", "browser-bridge.retry", en: false, vis: failed),
            ctl(r, "open-advanced-settings", "button", "button", "browser-bridge.advanced", en: false, vis: connected),
            ctl(r, "local-service-address", "status", "text", "browser-bridge.address"),
            ctl(r, "security-line", "status", "text", "browser-bridge.security-line"),
            ctl(r, "check-updates", "button", "button", "browser-bridge.check-updates"),
        ]
    }
}

struct BrowserBridgeView: View {
    let model: BrowserBridgeModel

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await model.handle(testID)
        }
        .frame(width: Route.browserBridge.width, height: Route.browserBridge.height, alignment: .topLeading)
    }
}
