//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import OSLog
import ShellKit
import SwiftUI

private let logger = Logger(
    subsystem: Bundle.main.bundleIdentifier ?? "io.github.mbuckaway.anton-cu",
    category: "launch-agent"
)

@main
struct AntonCUApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        Settings {
            EmptyView()
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let presenter: PanelPresenter
    private let launchRegistrar: AgentLaunchRegistrar
    private(set) var launchAgentStatus: AgentRegistrationStatus?
    private var statusItemController: StatusItemController?
    private var panelHost: PanelHostController?
    private var onboardingController: OnboardingWindowController?
    private var previewController: PreviewWindowController?
    private var hudWindow: RecordingHudWindow?

    override init() {
        presenter = PanelPresenter(client: UDSClient(configuration: .applicationDefault))
        launchRegistrar = AgentLaunchRegistrar()
        super.init()
    }

    func applicationDidFinishLaunching(_: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
        let launchStatus = launchRegistrar.registerOnLaunch()
        launchAgentStatus = launchStatus
        presenter.setLaunchAgentStatus(launchStatus)
        if let message = AgentLaunchNotice.message(for: launchStatus) {
            let outcome = String(describing: launchStatus)
            logger.error("Launch agent \(outcome, privacy: .public): \(message, privacy: .public)")
        }
        let status = StatusItemController()
        statusItemController = status
        panelHost = PanelHostController(presenter: presenter, statusItem: status.statusItem)
        status.onClick = { [weak self] in self?.panelHost?.toggle() }
        presenter.onMenuBarIconChanged = { [weak status] icon in
            status?.setIcon(icon)
        }
        onboardingController = OnboardingWindowController(presenter: presenter)
        previewController = PreviewWindowController(presenter: presenter)
        let window = RecordingHudWindow(model: presenter.hud)
        hudWindow = window
        window.updateVisibility(isLive: presenter.hud.isLive)
        Task { await presenter.start() }
        Task { await presenter.hud.refreshStatus() }
        if ProcessInfo.processInfo.environment["ANTON_CU_UI_PREVIEW"] == "1" {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.panelHost?.openDashboard()
            }
        }
        if let route = ProcessInfo.processInfo.environment["ANTON_CU_UI_ROUTE"] {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.panelHost?.open(routeSlug: route)
            }
        }
        if ProcessInfo.processInfo.environment["ANTON_CU_UI_ONBOARDING"] == "1" {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.panelHost?.openOnboarding()
            }
        }
        if ProcessInfo.processInfo.environment["ANTON_CU_UI_HUD"] == "1" {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.hudWindow?.updateVisibility(isLive: true)
            }
        }
        if ProcessInfo.processInfo.environment["ANTON_CU_UI_FLASH_PREVIEW"] == "1" {
            Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(1))
                self?.previewController?.show()
            }
        }
        if let out = ProcessInfo.processInfo.environment["ANTON_CU_CAPTURE_WINDOW"], !out.isEmpty {
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(3))
                captureVisibleWindows(to: out)
            }
        }
    }

    private func captureVisibleWindows(to path: String) {
        let windows = NSApp.windows.filter { $0.isVisible && $0.windowNumber > 0 && $0.frame.width > 0 }
        guard !windows.isEmpty else {
            logger.error("capture: no visible windows")
            return
        }
        for (index, window) in windows.enumerated() {
            let target = windows.count == 1 ? path : "\(path)-\(index).png"
            let process = Process()
            process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
            process.arguments = ["-x", "-l", "\(window.windowNumber)", target]
            do {
                try process.run()
                process.waitUntilExit()
                logger.error("capture: exit \(process.terminationStatus) window \(window.windowNumber) bounds \(String(describing: window.frame)) target \(target, privacy: .public)")
            } catch {
                logger.error("capture failed: \(error.localizedDescription, privacy: .public)")
            }
        }
    }
}
