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
        #expect(model.variant == .legacyAccessibility)
        #expect(model.guidePane == nil)
    }
}
