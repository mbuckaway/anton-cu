//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

struct CopyText: View {
    let key: String

    var body: some View {
        Text(Self.attributed(LocalizedCopy.rawValue(for: key)))
    }

    static func attributed(_ raw: String) -> AttributedString {
        if let rendered = try? AttributedString(
            markdown: raw,
            options: AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        ) {
            return rendered
        }
        return AttributedString(raw)
    }
}

struct VariantCopyText: View {
    let key: String
    var variant: Int = 0

    var body: some View {
        Text(CopyText.attributed(LocalizedCopy.variantValue(for: key, variant: variant)))
    }
}

struct ControlRow: View {
    let spec: ControlSpec
    let onAction: (String) async -> Void

    var body: some View {
        labelledContent
    }

    @ViewBuilder
    private var labelledContent: some View {
        if let labelKey = spec.a11yLabelKey {
            content
                .disabled(!spec.isEnabled)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Text(verbatim: LocalizedCopy.variantValue(
                    for: labelKey, variant: spec.valueVariant
                )))
                .accessibilityValue(Text(verbatim: accessibilityValue))
                .accessibilityIdentifier(spec.a11y)
        } else {
            content
                .disabled(!spec.isEnabled)
                .accessibilityIdentifier(spec.a11y)
                .accessibilityElement(children: .contain)
        }
    }

    private var accessibilityValue: String {
        if let valueKey = spec.valueKey {
            return LocalizedCopy.variantValue(for: valueKey, variant: spec.valueVariant)
        }
        return spec.valueText ?? ""
    }

    @ViewBuilder
    private var content: some View {
        if spec.role == "button" || spec.kind == "link" || spec.kind == "icon-button" {
            Button {
                Task { await onAction(spec.testID) }
            } label: {
                VariantCopyText(key: spec.copyKey, variant: spec.valueVariant)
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
