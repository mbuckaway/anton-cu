//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct ComputerAppsView: View {
    let model: ComputerAppsModel
    let presenter: PanelPresenter

    var body: some View {
        ControlsListView(controls: model.controls, texts: model.texts) { testID in
            if testID == "toggle-desktop-access" {
                await model.toggleDesktopAccess()
            } else if testID.hasPrefix("open-") {
                await presenter.handleComputerAppsAction(testID)
            } else {
                await model.handle(testID)
            }
        }
        .frame(width: Route.computerApps.width, height: Route.computerApps.height, alignment: .topLeading)
        .task { await model.panelDidOpen() }
        .onDisappear { model.panelDidHide() }
    }
}
