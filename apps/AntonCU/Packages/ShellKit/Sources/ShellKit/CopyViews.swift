//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct CopyText: View {
    let key: String

    var body: some View {
        Text(LocalizedStringKey(key))
    }
}

struct VariantCopyText: View {
    let key: String
    var variant: Int = 0

    var body: some View {
        let raw = Bundle.main.localizedString(forKey: key, value: key, table: nil)
        let parts = raw.components(separatedBy: " / ")
        return Text(verbatim: parts.indices.contains(variant) ? parts[variant] : raw)
    }
}

struct ControlRow: View {
    let spec: ControlSpec
    let onAction: (String) async -> Void

    var body: some View {
        HStack(spacing: 8) {
            switch spec.kind {
            case "switch":
                Toggle(isOn: Binding(
                    get: { spec.isOn ?? false },
                    set: { _ in Task { await onAction(spec.testID) } }
                )) {
                    CopyText(key: spec.copyKey)
                }
            case "button", "link", "icon-button":
                Button {
                    Task { await onAction(spec.testID) }
                } label: {
                    CopyText(key: spec.copyKey)
                }
                .disabled(!spec.isEnabled)
            default:
                VStack(alignment: .leading, spacing: 2) {
                    CopyText(key: spec.copyKey)
                    if let valueKey = spec.valueKey {
                        VariantCopyText(key: valueKey, variant: spec.valueVariant)
                    }
                }
            }
        }
        .opacity(spec.isVisible ? 1 : 0.5)
        .accessibilityIdentifier(spec.a11y)
        .accessibilityElement(children: .contain)
    }
}

struct ControlsListView: View {
    let controls: [ControlSpec]
    let texts: [TextSpec]
    let onAction: (String) async -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(texts) { text in
                    VariantCopyText(key: text.copyKey, variant: text.variant)
                        .font(.caption)
                }
                ForEach(controls) { control in
                    ControlRow(spec: control, onAction: onAction)
                }
            }
            .padding(12)
        }
        .scrollBounceBehavior(.basedOnSize)
    }
}
