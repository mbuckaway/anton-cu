//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct OnboardingCard: View {
    let model: OnboardingModel
    let onAction: (String) async -> Void

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            await onAction(testID)
        }
        .frame(width: Route.permissionsOnboarding.width, alignment: .topLeading)
        .task { await model.panelDidOpen() }
    }
}
