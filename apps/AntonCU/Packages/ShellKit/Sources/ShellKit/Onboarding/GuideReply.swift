//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum GuideReply {
    static func parse(_ value: JSONValue?) -> Result<(variant: GuideVariant, pane: GuidePane), AdminError> {
        guard let value,
              let variantRaw = value["variant"]?.string,
              let variant = GuideVariant(rawValue: variantRaw),
              let paneRaw = value["pane"]?.string,
              let pane = GuidePane(rawValue: paneRaw)
        else {
            return .failure(.unexpected(code: "invalid_guide"))
        }
        return .success((variant: variant, pane: pane))
    }
}
