// SPDX-License-Identifier: LicenseRef-Proprietary

//! The canonical alias map and the generic key set for tool arguments.
//!
//! Aliases are accepted on input and normalised to their canonical names.
//! Normalisation never emits an alias key.

use serde_json::{Map, Value};

/// The canonical argument names and the aliases accepted for each.
pub const ALIASES: &[(&str, &[&str])] = &[
    ("window_id", &["windowId", "id"]),
    ("screenshot_id", &["screenshotId", "screenshotID"]),
    ("index", &["element_index", "elementIndex"]),
    ("count", &["click_count", "clickCount"]),
    ("mouse_button", &["mouseButton"]),
    ("allow_foreground_fallback", &["allowForegroundFallback"]),
    ("verify_after", &["verifyAfter"]),
    ("disable_diff", &["disableDiff"]),
    (
        "additional_window_ids",
        &[
            "additionalScreenshotWindowIDs",
            "additional_screenshot_window_ids",
        ],
    ),
    ("keys", &["key"]),
    ("selection", &["selection_type", "selectionType"]),
    (
        "autosubmit",
        &["autosubmit_search_fields", "autosubmitSearchFields"],
    ),
    ("from_x", &["fromX"]),
    ("from_y", &["fromY"]),
    ("to_x", &["toX"]),
    ("to_y", &["toY"]),
];

/// The generic key set that every tool accepts.
pub const GENERIC_KEYS: &[&str] = &[
    "app",
    "elementIndex",
    "element_index",
    "id",
    "index",
    "pid",
    "screenshotID",
    "screenshotId",
    "screenshot_id",
    "window",
    "windowId",
    "window_id",
];

/// Rename every alias key to its canonical name.
///
/// An existing canonical value wins; the alias key is removed either way.
/// Unrelated keys stay unchanged.
pub fn normalise(args: &mut Map<String, Value>) {
    for (canonical, aliases) in ALIASES {
        for alias in *aliases {
            let Some(value) = args.remove(*alias) else {
                continue;
            };
            if !args.contains_key(*canonical) {
                args.insert((*canonical).to_owned(), value);
            }
        }
    }
}
