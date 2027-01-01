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
    private let openSafari: () -> Void
    private let copy: (String) -> Bool
    private(set) var state: BrowserBridgeState
    private(set) var copyState: CopyOutcome = .idle
    private(set) var safariDriverCopyState: CopyOutcome = .idle
    private(set) var selectedBrowser: String?

    static let safariDriverEnableCommand = "/usr/bin/safaridriver --enable"

    init(
        client: UDSClient, state: BrowserBridgeState = BrowserBridgeModel.resolved(),
        selectedBrowser: String? = "chrome",
        openSafari: @escaping () -> Void = HostActions.openSafari,
        copy: @escaping (String) -> Bool = PasteboardWriter.copy
    ) {
        self.client = client
        self.state = state
        self.selectedBrowser = selectedBrowser
        self.openSafari = openSafari
        self.copy = copy
    }

    static func setupStepsText(_ raw: String) -> String {
        raw.components(separatedBy: " / ").joined(separator: "\n")
    }

    static func resolved() -> BrowserBridgeState {
        .notInstalled
    }

    var footerVersion: String {
        LocalizedCopy.footerVersion(runtime: nil)
    }

    var updateStateKey: String {
        "state.update.up-to-date"
    }

    func handle(_ testID: String) async {
        switch testID {
        case "choose-chrome":
            selectedBrowser = "chrome"
        case "choose-edge":
            selectedBrowser = "edge"
        case "open-safari-settings":
            openSafari()
        case "copy-safari-setup":
            let raw = LocalizedCopy.rawValue(for: "browser-bridge.safari-steps")
            copyState = copy(Self.setupStepsText(raw)) ? .copied : .error
        case "copy-safaridriver-enable":
            safariDriverCopyState = copy(Self.safariDriverEnableCommand) ? .copied : .error
        case "check-updates":
            _ = try? await client.admin(op: "update.check", args: nil)
        default:
            break
        }
    }

    var texts: [TextSpec] {
        specs("""
        browser-bridge.subtitle browser-bridge.segment.a11y browser-bridge.safari-support.subtitle
        browser-bridge.safari-support.badge browser-bridge.safari-support.note
        browser-bridge.safari-support.isolation browser-bridge.safari-driver-optional
        browser-bridge.section.advanced browser-bridge.address.help
        browser-bridge.security-line state.bridge.presentation
        """)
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
            ctl(r, "choose-chrome", "button", "button", "browser-bridge.choose-chrome",
                en: notInstalled, on: selectedBrowser == "chrome"),
            ctl(r, "choose-edge", "button", "button", "browser-bridge.choose-edge",
                en: notInstalled, on: selectedBrowser == "edge"),
            ctl(r, "install-extension", "button", "button", "browser-bridge.install", en: false, vis: notInstalled),
            ctl(r, "safari-support", "status", "card", "browser-bridge.safari-support"),
            ctl(r, "safari-setup-steps", "list", "list", "browser-bridge.safari-steps"),
            ctl(r, "open-safari-settings", "button", "button", "browser-bridge.open-safari-settings"),
            ctl(r, "copy-safari-setup", "button", "button", "browser-bridge.copy-safari",
                tag: copyState == .copied ? 1 : 0),
            ctl(r, "safari-driver-optional", "status", "text", "browser-bridge.safari-driver-optional"),
            ctl(r, "copy-safaridriver-enable", "button", "button",
                "browser-bridge.copy-safaridriver-enable",
                tag: safariDriverCopyState == .copied ? 1 : 0),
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
    let presenter: PanelPresenter

    var body: some View {
        PanelScaffold(
            route: .browserBridge,
            rootSpec: controls.spec("browser-bridge"),
            titleKey: controls.spec("browser-bridge").copyKey,
            subtitleKey: "browser-bridge.subtitle",
            showBack: true,
            onBack: { presenter.pop() },
            footer: {
                PanelFooterBar(
                    version: model.footerVersion,
                    updateKey: model.updateStateKey,
                    checkSpec: controls.spec("check-updates"),
                    onAction: { await model.handle($0) }
                )
            },
            content: {
                VStack(alignment: .leading, spacing: 0) {
                    stateSegments
                    if model.state == .notInstalled {
                        notInstalledContent
                    } else {
                        statePlaceholder
                    }
                    advancedSection
                    SecurityLineView(
                        textKey: controls.spec("security-line").copyKey,
                        identifier: controls.spec("security-line").a11y
                    )
                }
            }
        )
    }

    private var controls: [ControlSpec] {
        model.controls
    }

    private var stateSegments: some View {
        let specs = [
            controls.spec("bridge-state-not-installed"),
            controls.spec("bridge-state-verifying"),
            controls.spec("bridge-state-connected"),
            controls.spec("bridge-state-failed"),
        ]
        let activeState = model.state.rawValue
        return VStack(alignment: .leading, spacing: 0) {
            SegmentGroup {
                ForEach(specs, id: \.testID) { spec in
                    let state = spec.testID.replacingOccurrences(of: "bridge-state-", with: "")
                    SegmentItem(spec: spec, isSelected: state == activeState)
                }
            }
            .accessibilityLabel(Text(LocalizedStringKey("browser-bridge.segment.a11y")))
            .padding(.horizontal, Size.footerGap)
            .padding(.bottom, Size.headerGap)
            CopyText(key: "state.bridge.presentation")
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .padding(.horizontal, Size.headerGap)
                .padding(.bottom, Size.headerGap)
        }
    }

    private var notInstalledContent: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            HStack(spacing: Size.footerGap) {
                browserChoice("choose-chrome", icon: .browser)
                browserChoice("choose-edge", icon: .browser)
            }
            SpecButton(spec: controls.spec("install-extension"), variant: .primary, block: true, icon: .download) {}
            safariSupportCard
        }
        .padding(.horizontal, Size.headerGap)
    }

    private func browserChoice(_ id: String, icon: IconName) -> some View {
        let spec = controls.spec(id)
        return SpecButton(spec: spec, variant: spec.isOn == true ? .primary : .default, block: true, icon: icon) {
            Task { await model.handle(spec.testID) }
        }
    }

    private var statePlaceholder: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            ForEach(
                [
                    "continue-verification", "pin-extension", "reinstall-extension",
                    "retry-connection", "open-advanced-settings",
                ],
                id: \.self
            ) { id in
                let spec = controls.spec(id)
                if spec.isVisible {
                    SpecButton(spec: spec) {}
                }
            }
        }
        .padding(.horizontal, Size.headerGap)
    }

    private var safariSupportCard: some View {
        let support = controls.spec("safari-support")
        let steps = controls.spec("safari-setup-steps")
        let open = controls.spec("open-safari-settings")
        let copySpec = controls.spec("copy-safari-setup")
        let optional = controls.spec("safari-driver-optional")
        let driverCopySpec = controls.spec("copy-safaridriver-enable")
        return CardView {
            VStack(alignment: .leading, spacing: Space.sm) {
                HStack(alignment: .center, spacing: Space.sm) {
                    HStack(spacing: Size.rowGap) {
                        IconTile(icon: .browser, glyphSize: 16)
                        VStack(alignment: .leading, spacing: 0) {
                            CopyText(key: support.copyKey)
                                .font(.antonRowTitle)
                                .foregroundStyle(Color.antText)
                            CopyText(key: "browser-bridge.safari-support.subtitle")
                                .font(.antonRowSub)
                                .foregroundStyle(Color.antSecondaryText)
                        }
                    }
                    Spacer(minLength: 0)
                    BadgeView(tone: .warn) {
                        CopyText(key: "browser-bridge.safari-support.badge")
                    }
                }
                CopyText(key: "browser-bridge.safari-support.note")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
                stepsList(spec: steps)
                CopyText(key: "browser-bridge.safari-support.isolation")
                    .font(.antonTiny)
                    .foregroundStyle(Color.antSecondaryText)
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: Size.rowTrailingGap) {
                    SpecButton(spec: open, small: true, icon: .external) {
                        Task { await model.handle(open.testID) }
                    }
                    SpecButton(spec: copySpec, small: true, icon: .copy) {
                        Task { await model.handle(copySpec.testID) }
                    }
                }
                safariDriverOptional(optional: optional, copySpec: driverCopySpec)
            }
            .padding(Inset.cardBody)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(support.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(support.copyKey)))
    }

    private func safariDriverOptional(optional: ControlSpec, copySpec: ControlSpec) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            CopyText(key: optional.copyKey)
                .font(.antonTiny)
                .foregroundStyle(Color.antSecondaryText)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityElement(children: .ignore)
                .accessibilityIdentifier(optional.a11y)
                .accessibilityLabel(Text(LocalizedStringKey(optional.copyKey)))
            HStack(spacing: Space.xs) {
                Text(verbatim: BrowserBridgeModel.safariDriverEnableCommand)
                    .font(.antonCode)
                    .foregroundStyle(Color.antText)
                SpecButton(spec: copySpec, small: true, icon: .copy) {
                    Task { await model.handle(copySpec.testID) }
                }
            }
        }
    }

    private func stepsList(spec: ControlSpec) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            ForEach(0 ..< 5, id: \.self) { index in
                HStack(alignment: .top, spacing: Space.xs) {
                    Text(verbatim: "\(index + 1).")
                        .font(.subheadline)
                        .foregroundStyle(Color.antSecondaryText)
                    VariantCopyText(key: spec.copyKey, variant: index)
                        .font(.subheadline)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityLabel(Text(LocalizedStringKey(spec.copyKey)))
    }

    private var advancedSection: some View {
        let address = controls.spec("local-service-address")
        return SectionView("browser-bridge.section.advanced") {
            CardView {
                VStack(alignment: .leading, spacing: Space.sm) {
                    CopyText(key: address.copyKey)
                        .font(.antonCode)
                        .foregroundStyle(Color.antText)
                        .accessibilityElement(children: .ignore)
                        .accessibilityIdentifier(address.a11y)
                        .accessibilityLabel(Text(LocalizedStringKey(address.copyKey)))
                    CopyText(key: "browser-bridge.address.help")
                        .font(.antonTiny)
                        .foregroundStyle(Color.antSecondaryText)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(Inset.cardBody)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.horizontal, Size.headerGap)
    }
}
