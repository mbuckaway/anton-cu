//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct StatusCardView: View {
    let model: StatusModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Anton-CU")
                .font(.headline)
            statusLine
            Divider()
            Button("Refresh") {
                Task { await model.refresh() }
            }
        }
        .padding(16)
        .frame(width: StatusPanelLayout.cardWidth, alignment: .leading)
        .background(.regularMaterial)
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    @ViewBuilder
    private var statusLine: some View {
        switch model.state {
        case .connecting:
            HStack(spacing: 8) {
                ProgressView()
                    .controlSize(.small)
                Text("Connecting to the local service…")
            }
        case let .connected(runtimeVersion, appCount):
            Text(StatusText.connected(runtimeVersion: runtimeVersion, appCount: appCount))
                .foregroundStyle(.secondary)
        case let .failed(error):
            VStack(alignment: .leading, spacing: 4) {
                Label(error.displayMessage, systemImage: "exclamationmark.triangle")
                Text("Refresh to try again.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }
}
