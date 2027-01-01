//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct PermissionGuideControlsTests {
    private typealias Support = PermissionGuideTestSupport
    private typealias Actions = PermissionGuideActionRecorder

    @Test("exposes keyed copy and controls for each phase", arguments: [
        (false, false, GuideVariant.legacyAccessibility, PermissionGuidePhase.accessibility, true),
        (true, false, .legacyAccessibility, .screenRecording, true),
        (true, false, .systemAppProtectionOverride, .screenRecording, false),
        (true, true, .legacyAccessibility, .done, true),
        (true, true, .systemAppProtectionOverride, .done, false),
    ])
    func controlsUseKeyedCopyAndPhaseState(
        accessibility: Bool, screen: Bool, variant: GuideVariant,
        phase: PermissionGuidePhase, showsDrag: Bool
    ) throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)
        model.begin(
            variant: variant,
            pane: variant == .legacyAccessibility ? .accessibility : .systemAppProtectionOverride,
            permissions: Support.snapshot(accessibility: accessibility, screen: screen)
        )
        let controls = model.controls
        let apply = controls.first { $0.testID == "permissions-apply" }
        let drag = controls.first { $0.testID == "guide-app-drag" }
        let choose = controls.first { $0.testID == "guide-app-choose" }

        #expect(model.phase == phase)
        #expect(model.showsDragAffordance == showsDrag)
        #expect(apply?.isVisible == (phase == .screenRecording))
        #expect(apply?.copyKey == "onboarding.finish")
        #expect(drag?.isVisible == (phase != .done && showsDrag))
        #expect(choose?.isVisible == (phase != .done && !showsDrag))
        #expect(controls.allSatisfy { CopyKeys.all.contains($0.copyKey) })
        #expect(model.texts.allSatisfy { CopyKeys.all.contains($0.copyKey) })
    }

    @Test("close and apply actions delegate to the injected hooks")
    func handleAppliesAction() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let actions = Actions()
        let model = Support.makeModel(environment, actions: actions)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: true, screen: false)
        )

        await model.handle("permissions-apply")
        await model.handle("unknown-action")
        model.endSession()

        #expect(actions.applied == 1)
        #expect(!model.isUserStarted)
        #expect(model.phase == .accessibility)
        #expect(model.variant == nil)
        #expect(model.guidePane == nil)
    }

    @Test("guide controls carry ten controls with the settings toggle after close")
    func guideControlOrder() throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)
        model.begin(
            variant: .legacyAccessibility,
            pane: .accessibility,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )

        let ids = model.controls.map(\.testID)

        #expect(ids.count == 10)
        #expect(ids == [
            "guide-close", "settings-accessibility-toggle", "guide-step-accessibility",
            "guide-step-screen-recording", "guide-step-done", "guide-hint", "guide-app-drag",
            "guide-app-choose", "guide-status", "permissions-apply",
        ])
    }

    @Test("guide title uses the screen recording key outside the accessibility phase", arguments: [
        (false, false, "onboarding.guide"),
        (true, false, "onboarding.guide.screen-recording"),
        (true, true, "onboarding.guide.screen-recording"),
    ])
    func guideTitleKey(accessibility: Bool, screen: Bool, expected: String) throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)
        model.begin(
            variant: .systemAppProtectionOverride,
            pane: .systemAppProtectionOverride,
            permissions: Support.snapshot(accessibility: accessibility, screen: screen)
        )

        #expect(model.titleKey == expected)
        #expect(CopyKeys.all.contains(model.titleKey))
    }

    @Test("variant accessibility labels resolve to one spoken string", arguments: [
        GuideVariant.legacyAccessibility, .systemAppProtectionOverride,
    ])
    func variantLabelsResolveToSingleString(variant: GuideVariant) throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let model = Support.makeModel(environment)
        model.begin(
            variant: variant,
            pane: variant == .legacyAccessibility ? .accessibility : .systemAppProtectionOverride,
            permissions: Support.snapshot(accessibility: false, screen: false)
        )

        for spec in model.controls {
            let key = spec.a11yLabelKey ?? spec.copyKey
            let raw = try #require(try CatalogFixture.value(for: key))
            let parts = raw.components(separatedBy: " / ")
            let resolved = parts.indices.contains(spec.valueVariant) ? parts[spec.valueVariant] : raw
            #expect(!resolved.contains(" / "), "\(key)")
            #expect(!resolved.isEmpty)
        }
        let controlsSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/DesignSystem/Components/Controls.swift"
        )
        #expect(controlsSource.contains("LocalizedCopy.variantValue"))
        #expect(!controlsSource.contains("LocalizedStringKey(spec.copyKey)"))
    }

    @Test("macOS 27.3+ copy uses the override and screen recording wording", arguments: [
        ("onboarding.guide.hint", "click +, choose Choose App…, select Anton-CU, and approve the request."),
        ("onboarding.guide.drag", "Use + → Choose App…"),
        ("onboarding.guide.status.waiting", "System Settings ▸ Privacy & Security ▸ System & App Protection Override"),
        ("onboarding.guide.status.on", "Anton-CU is allowed in System Settings ▸ Privacy & Security"),
        ("onboarding.guide.screen-recording.hint", "click + (Add), select Anton-CU, and turn it on."),
        ("onboarding.guide.screen-recording.on", "Screen & System Audio Recording is on."),
        ("onboarding.guide.screen-recording.waiting", "Screen & System Audio Recording"),
        ("onboarding.guide.screen-recording", "Screen & System Audio Recording"),
        ("onboarding.guide.choose-app", "+ → Choose App…"),
        ("onboarding.note.permissions", "click +, choose Choose App…, select Anton-CU, and approve the request."),
    ])
    func modernVariantCopyUsesOverrideWording(key: String, expected: String) throws {
        let raw = try #require(try CatalogFixture.value(for: key))
        let variants = raw.components(separatedBy: " / ")
        let modern = variants.count > 1 ? variants[1] : variants[0]

        #expect(modern.contains(expected))
        #expect(!modern.localizedCaseInsensitiveContains("drag Anton-CU into the Accessibility list"))
        #expect(!modern.contains("choose + and Choose App"))
    }
}
