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
        content
            .disabled(!spec.isEnabled)
            .accessibilityIdentifier(spec.a11y)
            .accessibilityElement(children: .contain)
    }

    @ViewBuilder
    private var content: some View {
        if spec.role == "button" || spec.kind == "link" || spec.kind == "icon-button" {
            Button {
                Task { await onAction(spec.testID) }
            } label: {
                CopyText(key: spec.copyKey)
            }
        } else if spec.kind == "switch" {
            Toggle(isOn: Binding(
                get: { spec.isOn ?? false },
                set: { _ in Task { await onAction(spec.testID) } }
            )) {
                CopyText(key: spec.copyKey)
            }
        } else {
            HStack(spacing: 8) {
                CopyText(key: spec.copyKey)
                if let valueKey = spec.valueKey {
                    VariantCopyText(key: valueKey, variant: spec.valueVariant)
                }
                if let valueText = spec.valueText {
                    Text(verbatim: valueText)
                }
            }
        }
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
                ForEach(controls.filter(\.isVisible)) { control in
                    ControlRow(spec: control, onAction: onAction)
                }
            }
            .padding(12)
        }
        .scrollBounceBehavior(.basedOnSize)
    }
}
