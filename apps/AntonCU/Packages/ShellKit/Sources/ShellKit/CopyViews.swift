//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

/// A keyed catalog string; the key comes from the closed `CopyKeys` set.
struct CopyText: View {
    let key: String

    var body: some View {
        Text(LocalizedStringKey(key))
    }
}

/// A catalog entry whose deck value carries ` / `-separated variants (state or OS guide variants).
struct VariantCopyText: View {
    let key: String
    let variant: Int

    var body: some View {
        let raw = Bundle.main.localizedString(forKey: key, value: key, table: nil)
        let parts = raw.components(separatedBy: " / ")
        let selected = parts.indices.contains(variant) ? parts[variant] : raw
        return Text(verbatim: selected)
    }
}

struct CopyValueText: View {
    let valueKey: String?
    let valueVariant: Int
    let valueText: String?

    var body: some View {
        if let valueKey {
            VariantCopyText(key: valueKey, variant: valueVariant)
        } else if let valueText {
            Text(verbatim: valueText)
        }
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
                    CopyValueText(valueKey: spec.valueKey, valueVariant: spec.valueVariant, valueText: spec.valueText)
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
