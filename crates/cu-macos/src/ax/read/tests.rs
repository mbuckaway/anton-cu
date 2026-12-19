// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the system reader and the live node provider.

use std::cell::{Cell, RefCell};

use cu_core::platform::{
    AppClassification, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider, PlatformError,
};

use super::{LiveProvider, MESSAGING_TIMEOUT_SECONDS, SystemAXReader};
use crate::ax::attrs::{AX_VALUE_TYPE_ERROR, AttributeMap, RawValue};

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
fn test_live_provider_reads_bulk_once_and_actions_once() {
    let bulk_calls = Cell::new(0_usize);
    let action_calls = Cell::new(0_usize);
    let attributes = map(&[("AXRole", string("AXButton"))]);
    let provider = LiveProvider::new(
        |_: &NodeRef| {
            bulk_calls.set(bulk_calls.get() + 1);
            Some(attributes.clone())
        },
        |_: &NodeRef| {
            action_calls.set(action_calls.get() + 1);
            Some(vec!["AXPress".to_owned()])
        },
    );

    let result = provider.read_node_attrs(&NodeRef::new(3));

    assert_eq!(
        result,
        Ok(NodeAttrs {
            role: Some("AXButton".to_owned()),
            actions: vec!["AXPress".to_owned()],
            ..NodeAttrs::default()
        })
    );
    assert_eq!((bulk_calls.get(), action_calls.get()), (1, 1));
}

#[test]
fn test_live_provider_bulk_failure_keeps_actions() {
    let action_calls = Cell::new(0_usize);
    let provider = LiveProvider::new(
        |_: &NodeRef| None,
        |_: &NodeRef| {
            action_calls.set(action_calls.get() + 1);
            Some(vec!["AXPress".to_owned()])
        },
    );

    let result = provider.read_node_attrs(&NodeRef::new(1));

    assert_eq!(
        result,
        Ok(NodeAttrs {
            actions: vec!["AXPress".to_owned()],
            ..NodeAttrs::default()
        })
    );
    assert_eq!(action_calls.get(), 1);
}

#[test]
fn test_live_provider_action_failure_returns_empty_actions() {
    let provider = LiveProvider::new(
        |_: &NodeRef| Some(map(&[("AXRole", string("AXButton"))])),
        |_: &NodeRef| None,
    );

    let result = provider.read_node_attrs(&NodeRef::new(1));

    assert_eq!(
        result,
        Ok(NodeAttrs {
            role: Some("AXButton".to_owned()),
            ..NodeAttrs::default()
        })
    );
}

#[test]
fn test_live_provider_focus_match_sets_focused_true() {
    let attributes = map(&[("AXFocused", RawValue::Bool(false))]);
    let provider = LiveProvider::with_focus(
        |_: &NodeRef| Some(attributes.clone()),
        |_: &NodeRef| None,
        NodeRef::new(3),
    );

    let result = provider.read_node_attrs(&NodeRef::new(3));

    assert_eq!(
        result,
        Ok(NodeAttrs {
            focused: Some(true),
            ..NodeAttrs::default()
        })
    );
}

#[test]
fn test_live_provider_focus_mismatch_sets_focused_false() {
    let attributes = map(&[("AXFocused", RawValue::Bool(true))]);
    let provider = LiveProvider::with_focus(
        |_: &NodeRef| Some(attributes.clone()),
        |_: &NodeRef| None,
        NodeRef::new(3),
    );

    let result = provider.read_node_attrs(&NodeRef::new(4));

    assert_eq!(
        result,
        Ok(NodeAttrs {
            focused: Some(false),
            ..NodeAttrs::default()
        })
    );
}

#[test]
fn test_live_provider_set_messaging_timeout_is_a_no_op() {
    let provider = LiveProvider::new(|_: &NodeRef| Some(AttributeMap::new()), |_: &NodeRef| None);

    provider.set_messaging_timeout(0.2);
    let result = provider.read_node_attrs(&NodeRef::new(0));

    assert_eq!(result, Ok(NodeAttrs::default()));
}

#[test]
fn test_system_reader_timeout_constant_is_the_exact_float() {
    assert_eq!(MESSAGING_TIMEOUT_SECONDS.to_bits(), 0x3e4c_cccd);
    assert_eq!(
        MESSAGING_TIMEOUT_SECONDS,
        cu_core::platform::AX_MESSAGING_TIMEOUT_SECONDS
    );
}

#[test]
fn test_system_reader_debug_omits_callbacks() {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (0, None::<RawValue>),
        |_: &u32, _: &[String]| None::<Vec<RawValue>>,
    );

    let rendered = format!("{reader:?}");

    assert_eq!(rendered, "SystemAXReader { .. }");
}

#[test]
fn test_live_provider_debug_shows_focus_and_omits_callbacks() {
    let provider = LiveProvider::with_focus(
        |_: &NodeRef| None::<AttributeMap>,
        |_: &NodeRef| None::<Vec<String>>,
        NodeRef::new(3),
    );

    let rendered = format!("{provider:?}");

    assert!(rendered.starts_with("LiveProvider {"));
    assert!(rendered.contains("focus: Some(NodeRef"));
    assert!(!rendered.contains("bulk"));
    assert!(!rendered.contains("actions"));
}

#[test]
fn test_live_provider_observation_runtime_methods_are_safe_defaults() {
    // Arrange
    let provider = LiveProvider::new(|_: &NodeRef| None, |_: &NodeRef| None);
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    // Act
    let classification = provider.classify_app(42);
    provider.prime_chromium_ax(42);
    let monitor = provider.acquire_monitor(42);
    let captured = provider.capture_snapshot(&request);
    let readback = provider.readback_capture(42, Some(7));

    // Assert
    assert_eq!(
        (classification, monitor, captured, readback),
        (
            AppClassification::default(),
            Ok(()),
            Err(PlatformError::Unavailable),
            Ok(()),
        )
    );
}

#[test]
fn test_system_reader_sets_timeout_before_single_read() {
    let events = RefCell::new(Vec::new());
    let seconds = Cell::new(0.0_f32);
    let reader = SystemAXReader::new(
        |_: &u32, value: f32| {
            seconds.set(value);
            events.borrow_mut().push("timeout");
        },
        |_: &u32, name: &str| {
            events.borrow_mut().push("single");
            (0, Some(RawValue::String(name.to_owned())))
        },
        |_: &u32, _: &[String]| {
            events.borrow_mut().push("multi");
            None
        },
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned()]);

    assert_eq!(seconds.get(), 0.2_f32);
    assert_eq!(*events.borrow(), vec!["timeout", "single"]);
    assert_eq!(result, Some(map(&[("AXRole", string("AXRole"))])));
}

#[test]
fn test_system_reader_sets_timeout_before_multi_read() {
    let events = RefCell::new(Vec::new());
    let seconds = Cell::new(0.0_f32);
    let reader = SystemAXReader::new(
        |_: &u32, value: f32| {
            seconds.set(value);
            events.borrow_mut().push("timeout");
        },
        |_: &u32, _: &str| {
            events.borrow_mut().push("single");
            (0, None)
        },
        |_: &u32, _: &[String]| {
            events.borrow_mut().push("multi");
            Some(vec![string("AXButton"), string("Save")])
        },
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned(), "AXTitle".to_owned()]);

    assert_eq!(seconds.get(), 0.2_f32);
    assert_eq!(*events.borrow(), vec!["timeout", "multi"]);
    assert_eq!(
        result,
        Some(map(&[
            ("AXRole", string("AXButton")),
            ("AXTitle", string("Save")),
        ]))
    );
}

#[test]
fn test_system_reader_single_failure_returns_type_5_value() {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (-25_204, Some(string("ignored"))),
        |_: &u32, _: &[String]| None,
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned()]);

    assert_eq!(result, Some(map(&[("AXRole", RawValue::AxError(-25_204))])));
    assert_eq!(AX_VALUE_TYPE_ERROR, 5);
}

#[test]
fn test_system_reader_single_success_with_nil_value_returns_none() {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (0, None),
        |_: &u32, _: &[String]| None,
    );

    let result = reader.read(&7_u32, &["AXTitle".to_owned()]);

    assert_eq!(result, None);
}

#[test]
fn test_system_reader_multi_failure_drops_the_value() {
    let single_calls = Cell::new(0_usize);
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| {
            single_calls.set(single_calls.get() + 1);
            (0, Some(string("unexpected")))
        },
        |_: &u32, _: &[String]| None,
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned(), "AXTitle".to_owned()]);

    assert_eq!(result, None);
    assert_eq!(single_calls.get(), 0);
}

#[test]
fn test_system_reader_multi_zip_truncates_to_shorter_list() {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (0, None),
        |_: &u32, _: &[String]| Some(vec![string("AXButton")]),
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned(), "AXTitle".to_owned()]);

    assert_eq!(result, Some(map(&[("AXRole", string("AXButton"))])));
}

#[test]
fn test_system_reader_multi_duplicate_names_last_wins() {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (0, None),
        |_: &u32, _: &[String]| Some(vec![string("first"), string("last")]),
    );

    let result = reader.read(&7_u32, &["AXRole".to_owned(), "AXRole".to_owned()]);

    assert_eq!(result, Some(map(&[("AXRole", string("last"))])));
}

#[test]
fn test_system_reader_empty_attributes_uses_multi_path() {
    let events = RefCell::new(Vec::new());
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| events.borrow_mut().push("timeout"),
        |_: &u32, _: &str| {
            events.borrow_mut().push("single");
            (0, None)
        },
        |_: &u32, _: &[String]| {
            events.borrow_mut().push("multi");
            Some(Vec::new())
        },
    );

    let result = reader.read(&7_u32, &[]);

    assert_eq!(result, Some(AttributeMap::new()));
    assert_eq!(*events.borrow(), vec!["timeout", "multi"]);
}

fn read_with_reused_callbacks(
    status: i32,
    value: Option<RawValue>,
    names: &[String],
) -> Option<AttributeMap> {
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (status, value.clone()),
        |_: &u32, _: &[String]| Some(Vec::new()),
    );
    reader.read(&7_u32, names)
}

#[test]
fn test_system_reader_reused_callbacks_cover_single_status_paths() {
    // Arrange
    let role = [String::from("AXRole")];
    let names = [String::from("AXRole"), String::from("AXTitle")];

    // Act
    let success =
        read_with_reused_callbacks(0, Some(RawValue::String("AXButton".to_owned())), &role);
    let missing = read_with_reused_callbacks(0, None, &role);
    let failure = read_with_reused_callbacks(-25_204, None, &role);
    let multi = read_with_reused_callbacks(0, None, &names);

    // Assert
    assert_eq!(success, Some(map(&[("AXRole", string("AXButton"))])));
    assert_eq!(missing, None);
    assert_eq!(
        failure,
        Some(map(&[("AXRole", RawValue::AxError(-25_204))]))
    );
    assert_eq!(multi, Some(AttributeMap::new()));
}
