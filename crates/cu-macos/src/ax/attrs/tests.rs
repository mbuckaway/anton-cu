// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for accessibility attribute semantics.

use std::collections::BTreeSet;

use cu_core::platform::NodeAttrs;

use super::{
    AX_VALUE_TYPE_ERROR, AttributeMap, BOOLEAN_ATTRIBUTE_NAMES, BULK_ATTRIBUTE_NAMES,
    FULLSCREEN_ATTRIBUTE, GEOMETRY_ATTRIBUTE_NAMES, RawValue, STRING_ATTRIBUTE_NAMES,
    build_node_attrs,
};

fn map(entries: &[(&str, RawValue)]) -> AttributeMap {
    let mut attributes = AttributeMap::new();
    for (name, value) in entries {
        attributes.insert(*name, value.clone());
    }
    attributes
}

fn string(value: &str) -> RawValue {
    RawValue::String(value.to_owned())
}

#[test]
fn test_attrs_bulk_names_cover_every_attribute_once() {
    let expected: BTreeSet<&str> = STRING_ATTRIBUTE_NAMES
        .iter()
        .copied()
        .chain(BOOLEAN_ATTRIBUTE_NAMES.iter().copied())
        .chain(GEOMETRY_ATTRIBUTE_NAMES.iter().copied())
        .chain(std::iter::once(FULLSCREEN_ATTRIBUTE))
        .collect();
    let actual: BTreeSet<&str> = BULK_ATTRIBUTE_NAMES.iter().copied().collect();

    assert_eq!((actual, BULK_ATTRIBUTE_NAMES.len()), (expected, 14));
}

#[test]
fn test_attrs_ax_value_type_error_is_5() {
    assert_eq!(AX_VALUE_TYPE_ERROR, 5);
}

#[test]
fn test_attrs_attribute_map_keeps_unknown_names_and_replaces_values() {
    let mut attributes = AttributeMap::new();
    let first = attributes.insert("CustomZ", RawValue::Bool(true));
    let second = attributes.insert("CustomA", RawValue::Bool(false));
    let replaced = attributes.insert("CustomZ", string("new"));

    assert_eq!(
        (first, second, replaced),
        (None, None, Some(RawValue::Bool(true)))
    );
    assert_eq!(attributes.get("CustomA"), Some(&RawValue::Bool(false)));
    assert_eq!(attributes.get("CustomZ"), Some(&string("new")));
    assert_eq!(attributes.get("Missing"), None);
}

#[test]
fn test_attrs_attribute_map_replaces_known_name_in_place() {
    let mut attributes = AttributeMap::new();
    let first = attributes.insert("AXRole", string("AXButton"));
    let replaced = attributes.insert("AXRole", string("AXWindow"));

    assert_eq!(
        (first, replaced, attributes.get("AXRole")),
        (None, Some(string("AXButton")), Some(&string("AXWindow")))
    );
}

#[test]
fn test_attrs_all_eight_strings_are_mapped() {
    let attributes = map(&[
        ("AXRole", string("AXButton")),
        ("AXSubrole", string("AXPressButton")),
        ("AXTitle", string("Save")),
        ("AXValue", string("unchecked")),
        ("AXDescription", string("Save document")),
        ("AXHelp", string("Saves the document")),
        ("AXURL", RawValue::Url("file:///tmp/doc".to_owned())),
        ("AXIdentifier", string("save-button")),
    ]);

    let attrs = build_node_attrs(&attributes, None, vec!["AXPress".to_owned()]);

    assert_eq!(
        attrs,
        NodeAttrs {
            role: Some("AXButton".to_owned()),
            subrole: Some("AXPressButton".to_owned()),
            title: Some("Save".to_owned()),
            value: Some("unchecked".to_owned()),
            description: Some("Save document".to_owned()),
            help: Some("Saves the document".to_owned()),
            url: Some("file:///tmp/doc".to_owned()),
            identifier: Some("save-button".to_owned()),
            actions: vec!["AXPress".to_owned()],
            ..NodeAttrs::default()
        }
    );
}

#[test]
fn test_attrs_string_value_converts_booleans_to_text() {
    let attributes = map(&[
        ("AXTitle", RawValue::Bool(true)),
        ("AXDescription", RawValue::Bool(false)),
        ("AXHelp", RawValue::Other),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(
        (attrs.title, attrs.description, attrs.help),
        (Some("true".to_owned()), Some("false".to_owned()), None)
    );
}

#[test]
fn test_attrs_url_accepts_url_string_and_ignores_other_values() {
    let from_url = build_node_attrs(
        &map(&[("AXURL", RawValue::Url("file:///a".to_owned()))]),
        None,
        Vec::new(),
    );
    let from_string = build_node_attrs(&map(&[("AXURL", string("https://a"))]), None, Vec::new());
    let from_other = build_node_attrs(&map(&[("AXURL", RawValue::Other)]), None, Vec::new());

    assert_eq!(
        (from_url.url, from_string.url, from_other.url),
        (
            Some("file:///a".to_owned()),
            Some("https://a".to_owned()),
            None
        )
    );
}

#[test]
fn test_attrs_missing_map_leaves_strings_none() {
    let attrs = build_node_attrs(&AttributeMap::new(), None, Vec::new());

    assert_eq!(
        (
            attrs.role,
            attrs.subrole,
            attrs.title,
            attrs.value,
            attrs.description,
            attrs.help,
            attrs.url,
            attrs.identifier,
        ),
        (None, None, None, None, None, None, None, None)
    );
}

#[test]
fn test_attrs_enabled_accepts_only_booleans() {
    let enabled = build_node_attrs(
        &map(&[("AXEnabled", RawValue::Bool(true))]),
        None,
        Vec::new(),
    );
    let disabled = build_node_attrs(
        &map(&[("AXEnabled", RawValue::Bool(false))]),
        None,
        Vec::new(),
    );
    let text = build_node_attrs(&map(&[("AXEnabled", string("true"))]), None, Vec::new());
    let absent = build_node_attrs(&AttributeMap::new(), None, Vec::new());

    assert_eq!(
        (
            enabled.enabled,
            disabled.enabled,
            text.enabled,
            absent.enabled
        ),
        (Some(true), Some(false), None, None)
    );
}

#[test]
fn test_attrs_focused_identity_overrides_attribute_in_both_directions() {
    let attributes = map(&[("AXFocused", RawValue::Bool(false))]);
    let forced_true = build_node_attrs(&attributes, Some(true), Vec::new());
    let forced_false = build_node_attrs(
        &map(&[("AXFocused", RawValue::Bool(true))]),
        Some(false),
        Vec::new(),
    );

    assert_eq!(
        (forced_true.focused, forced_false.focused),
        (Some(true), Some(false))
    );
}

#[test]
fn test_attrs_focused_reads_tri_state_from_boolean_attribute() {
    let focused_true = build_node_attrs(
        &map(&[("AXFocused", RawValue::Bool(true))]),
        None,
        Vec::new(),
    );
    let focused_false = build_node_attrs(
        &map(&[("AXFocused", RawValue::Bool(false))]),
        None,
        Vec::new(),
    );
    let non_bool = build_node_attrs(&map(&[("AXFocused", string("true"))]), None, Vec::new());
    let absent = build_node_attrs(&AttributeMap::new(), None, Vec::new());

    assert_eq!(
        (
            focused_true.focused,
            focused_false.focused,
            non_bool.focused,
            absent.focused,
        ),
        (Some(true), Some(false), None, None)
    );
}

#[test]
fn test_attrs_position_requires_point_value() {
    let point = build_node_attrs(
        &map(&[("AXPosition", RawValue::Point([1.0, 2.0]))]),
        None,
        Vec::new(),
    );
    let wrong_size = build_node_attrs(
        &map(&[("AXPosition", RawValue::Size([1.0, 2.0]))]),
        None,
        Vec::new(),
    );
    let text = build_node_attrs(&map(&[("AXPosition", string("1,2"))]), None, Vec::new());

    assert_eq!(
        (point.position, wrong_size.position, text.position),
        (Some([1.0, 2.0]), None, None)
    );
}

#[test]
fn test_attrs_size_requires_size_value() {
    let size = build_node_attrs(
        &map(&[("AXSize", RawValue::Size([3.0, 4.0]))]),
        None,
        Vec::new(),
    );
    let wrong_point = build_node_attrs(
        &map(&[("AXSize", RawValue::Point([3.0, 4.0]))]),
        None,
        Vec::new(),
    );
    let wrong_rect = build_node_attrs(
        &map(&[("AXSize", RawValue::Rect([1.0, 2.0, 3.0, 4.0]))]),
        None,
        Vec::new(),
    );

    assert_eq!(
        (size.size, wrong_point.size, wrong_rect.size),
        (Some([3.0, 4.0]), None, None)
    );
}

#[test]
fn test_attrs_frame_fills_missing_position_and_size() {
    let attributes = map(&[("AXFrame", RawValue::Rect([1.0, 2.0, 3.0, 4.0]))]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(
        (attrs.position, attrs.size),
        (Some([1.0, 2.0]), Some([3.0, 4.0]))
    );
}

#[test]
fn test_attrs_frame_does_not_overwrite_present_position() {
    let attributes = map(&[
        ("AXPosition", RawValue::Point([7.0, 8.0])),
        ("AXFrame", RawValue::Rect([1.0, 2.0, 3.0, 4.0])),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(
        (attrs.position, attrs.size),
        (Some([7.0, 8.0]), Some([3.0, 4.0]))
    );
}

#[test]
fn test_attrs_frame_does_not_overwrite_present_size() {
    let attributes = map(&[
        ("AXSize", RawValue::Size([9.0, 10.0])),
        ("AXFrame", RawValue::Rect([1.0, 2.0, 3.0, 4.0])),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(
        (attrs.position, attrs.size),
        (Some([1.0, 2.0]), Some([9.0, 10.0]))
    );
}

#[test]
fn test_attrs_frame_leaves_present_position_and_size_unchanged() {
    let attributes = map(&[
        ("AXPosition", RawValue::Point([7.0, 8.0])),
        ("AXSize", RawValue::Size([9.0, 10.0])),
        ("AXFrame", RawValue::Rect([1.0, 2.0, 3.0, 4.0])),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(
        (attrs.position, attrs.size),
        (Some([7.0, 8.0]), Some([9.0, 10.0]))
    );
}

#[test]
fn test_attrs_frame_requires_rect_value() {
    let attributes = map(&[("AXFrame", RawValue::Point([1.0, 2.0]))]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!((attrs.position, attrs.size), (None, None));
}

#[test]
fn test_attrs_fullscreen_is_read_only_for_axwindow_role() {
    let window = build_node_attrs(
        &map(&[
            ("AXRole", string("AXWindow")),
            ("AXFullScreen", RawValue::Bool(true)),
        ]),
        None,
        Vec::new(),
    );
    let window_false = build_node_attrs(
        &map(&[
            ("AXRole", string("AXWindow")),
            ("AXFullScreen", RawValue::Bool(false)),
        ]),
        None,
        Vec::new(),
    );
    let button = build_node_attrs(
        &map(&[
            ("AXRole", string("AXButton")),
            ("AXFullScreen", RawValue::Bool(true)),
        ]),
        None,
        Vec::new(),
    );
    let no_role = build_node_attrs(
        &map(&[("AXFullScreen", RawValue::Bool(true))]),
        None,
        Vec::new(),
    );

    assert_eq!(
        (
            window.fullscreen,
            window_false.fullscreen,
            button.fullscreen,
            no_role.fullscreen,
        ),
        (Some(true), Some(false), None, None)
    );
}

#[test]
fn test_attrs_fullscreen_rejects_non_boolean_value_for_window() {
    let attributes = map(&[
        ("AXRole", string("AXWindow")),
        ("AXFullScreen", string("true")),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(attrs.fullscreen, None);
}

#[test]
fn test_attrs_fullscreen_role_is_case_sensitive() {
    let attributes = map(&[
        ("AXRole", string("axwindow")),
        ("AXFullScreen", RawValue::Bool(true)),
    ]);

    let attrs = build_node_attrs(&attributes, None, Vec::new());

    assert_eq!(attrs.fullscreen, None);
}

#[test]
fn test_attrs_actions_are_preserved() {
    let actions = vec!["AXPress".to_owned(), "AXShowMenu".to_owned()];

    let attrs = build_node_attrs(&AttributeMap::new(), None, actions.clone());

    assert_eq!(attrs.actions, actions);
}
