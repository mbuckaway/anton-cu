//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct OnboardingCard: View {
    let model: OnboardingModel
    let onGuideOpen: (GuidePane) -> Void = { _ in }

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await model.handle(testID)
            if testID == "settings-accessibility-toggle", let pane = model.openGuidePane() {
                onGuideOpen(pane)
            }
        }
        .frame(width: Route.permissionsOnboarding.width, alignment: .topLeading)
        .task { await model.panelDidOpen() }
    }
}
