// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `select_text` host seams (RE4 RT42).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cu_core::input::preflight::MockActionWindowState;
use cu_core::input::select_text::{
    CachedNodeLookup, ERROR_NO_CACHED_SNAPSHOT, ElementHandle, SelectTextHost, SelectTextSelection,
};
use cu_core::platform::PlatformError;
use cu_core::tools::select_text::Selection;
use mockall::predicate::eq;

use super::{
    ActionRecord, LastActionMarker, MacSelectTextHost, SelectTextSeams, TextSelectBackend,
    preferred_index_target_point, prepare_select_text_anchor, range_arguments,
    record_action_at_point, select_text_with, snapshot_index_error_builder,
    snapshot_index_error_with, text_selection_range,
};

const TARGET_PID: i32 = 42;
const ELEMENT: ElementHandle = ElementHandle(9);

fn selection() -> SelectTextSelection {
    SelectTextSelection {
        text: "hello".to_owned(),
        prefix: None,
        suffix: None,
        selection: Selection::Text,
    }
}

type Counters = Vec<Arc<AtomicUsize>>;

fn counted_seams() -> (SelectTextSeams, Counters) {
    let counts: Vec<Arc<AtomicUsize>> = (0..6).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let cached_node = next.next().unwrap_or_default();
    let cached_element = next.next().unwrap_or_default();
    let resolve = next.next().unwrap_or_default();
    let record = next.next().unwrap_or_default();
    let select = next.next().unwrap_or_default();
    let range = next.next().unwrap_or_default();
    let seams = SelectTextSeams {
        cached_node: Arc::new(move |_pid, _index| {
            cached_node.fetch_add(1, Ordering::SeqCst);
            CachedNodeLookup::Present
        }),
        cached_element: Arc::new(move |_pid, _index| {
            cached_element.fetch_add(1, Ordering::SeqCst);
            Some(ELEMENT)
        }),
        resolve_element: Arc::new(move |_pid, _index| {
            resolve.fetch_add(1, Ordering::SeqCst);
            Ok(ELEMENT)
        }),
        record_action: Arc::new(move |_pid, _index, _kind| {
            record.fetch_add(1, Ordering::SeqCst);
        }),
        ax_select_text: Arc::new(move |_pid, _element, _selection| {
            select.fetch_add(1, Ordering::SeqCst);
            Ok("selected".to_owned())
        }),
        ax_set_selected_text_range: Arc::new(move |_pid, _element, _start, _length| {
            range.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };
    (seams, counts)
}

#[test]
fn test_select_text_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacSelectTextHost::with_seams(seams);

    // Act
    let node = host.cached_node(TARGET_PID, 1);
    let cached = host.cached_element(TARGET_PID, 1);
    let resolved = host.resolve_element(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 10);
    let selected = host.ax_select_text(TARGET_PID, ELEMENT, &selection());
    let ranged = host.ax_set_selected_text_range(TARGET_PID, ELEMENT, 1, 2);

    // Assert
    assert_eq!(node, CachedNodeLookup::Present);
    assert_eq!(cached, Some(ELEMENT));
    assert_eq!(resolved, Ok(ELEMENT));
    assert_eq!(selected, Ok("selected".to_owned()));
    assert_eq!(ranged, Ok(()));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 6]);
}

fn selection_with(
    text: &str,
    prefix: Option<&str>,
    suffix: Option<&str>,
    selection: Selection,
) -> SelectTextSelection {
    SelectTextSelection {
        text: text.to_owned(),
        prefix: prefix.map(str::to_owned),
        suffix: suffix.map(str::to_owned),
        selection,
    }
}

#[test]
fn test_select_text_snapshot_index_error_builder_missing_count_returns_no_cached() {
    // Act
    let result = snapshot_index_error_builder(5, None, None);

    // Assert
    assert_eq!(result.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
}

#[test]
fn test_select_text_snapshot_index_error_builder_in_range_returns_none() {
    // Act
    let first = snapshot_index_error_builder(0, Some(3), Some(1.0));
    let last = snapshot_index_error_builder(2, Some(3), None);

    // Assert
    assert_eq!(first, None);
    assert_eq!(last, None);
}

#[test]
fn test_select_text_snapshot_index_error_builder_negative_index_returns_typed_refusal() {
    // Act
    let result = snapshot_index_error_builder(-1, Some(3), Some(1.0));

    // Assert
    assert_eq!(
        result.as_deref(),
        Some("index -1 is out of range for 3 saved nodes")
    );
}

#[test]
fn test_select_text_snapshot_index_error_builder_high_index_returns_typed_refusal() {
    // Act
    let result = snapshot_index_error_builder(3, Some(3), None);

    // Assert
    assert_eq!(
        result.as_deref(),
        Some("index 3 is out of range for 3 saved nodes")
    );
}

#[test]
fn test_select_text_snapshot_index_error_builder_zero_count_returns_typed_refusal() {
    // Act
    let result = snapshot_index_error_builder(0, Some(0), None);

    // Assert
    assert_eq!(
        result.as_deref(),
        Some("index 0 is out of range for 0 saved nodes")
    );
}

#[test]
fn test_select_text_snapshot_index_error_with_absent_snapshot_returns_no_cached() {
    // Arrange
    let calls = Cell::new(0);

    // Act
    let result = snapshot_index_error_with(5, || {
        calls.set(calls.get() + 1);
        None
    });

    // Assert
    assert_eq!(result.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_select_text_snapshot_index_error_with_present_snapshot_uses_count() {
    // Act
    let result = snapshot_index_error_with(5, || Some((2, Some(1.0))));

    // Assert
    assert_eq!(
        result.as_deref(),
        Some("index 5 is out of range for 2 saved nodes")
    );
}

#[test]
fn test_select_text_preferred_index_target_point_uses_live_frame_center() {
    // Act
    let point = preferred_index_target_point(
        Some([1.0, 2.0]),
        Some([4.0, 6.0]),
        Some([10.0, 20.0, 100.0, 50.0]),
    );

    // Assert
    assert_eq!(point, Some((60.0, 45.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_falls_back_on_zero_live_size() {
    // Act
    let point = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([10.0, 20.0, 0.0, 50.0]),
    );

    // Assert
    assert_eq!(point, Some((10.0, 16.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_falls_back_on_negative_height() {
    // Act
    let point = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([10.0, 20.0, 100.0, -1.0]),
    );

    // Assert
    assert_eq!(point, Some((10.0, 16.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_falls_back_on_nonfinite_origin() {
    // Act
    let point = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([f64::NAN, 20.0, 100.0, 50.0]),
    );

    // Assert
    assert_eq!(point, Some((10.0, 16.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_falls_back_on_nonfinite_size() {
    // Act
    let point = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([10.0, 20.0, f64::INFINITY, 50.0]),
    );

    // Assert
    assert_eq!(point, Some((10.0, 16.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_uses_node_center_without_live_frame() {
    // Act
    let point = preferred_index_target_point(Some([1.0, 2.0]), Some([4.0, 6.0]), None);

    // Assert
    assert_eq!(point, Some((3.0, 5.0)));
}

#[test]
fn test_select_text_preferred_index_target_point_missing_geometry_returns_none() {
    // Act / Assert
    assert_eq!(
        preferred_index_target_point(None, Some([1.0, 2.0]), None),
        None
    );
    assert_eq!(
        preferred_index_target_point(Some([1.0, 2.0]), None, None),
        None
    );
    assert_eq!(preferred_index_target_point(None, None, None), None);
}

#[test]
fn test_select_text_preferred_index_target_point_nonfinite_node_geometry_returns_none() {
    // Act / Assert
    assert_eq!(
        preferred_index_target_point(Some([f64::NAN, 2.0]), Some([4.0, 6.0]), None),
        None
    );
    assert_eq!(
        preferred_index_target_point(Some([1.0, 2.0]), Some([4.0, f64::NAN]), None),
        None
    );
}

#[test]
fn test_select_text_record_action_stores_marker_and_calls_overlay_with_point() {
    // Arrange
    let mut markers = HashMap::new();
    let overlay = Cell::new(None);

    // Act
    let result = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind: 10,
            pid: TARGET_PID,
            point: Some((1.0, 2.0)),
            end_point: None,
            show_overlay: true,
        },
        |point| overlay.set(Some(point)),
    );

    // Assert
    let expected = LastActionMarker {
        kind: 10,
        pid: TARGET_PID,
        point: (1.0, 2.0),
        end_point: None,
    };
    assert_eq!(result, Some(expected));
    assert_eq!(markers.get(&TARGET_PID), Some(&expected));
    assert_eq!(overlay.get(), Some((1.0, 2.0)));
}

#[test]
fn test_select_text_record_action_overwrites_existing_marker_for_pid() {
    // Arrange
    let mut markers = HashMap::new();
    let _ = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind: 8,
            pid: TARGET_PID,
            point: Some((1.0, 2.0)),
            end_point: None,
            show_overlay: false,
        },
        |_point| {},
    );

    // Act
    let result = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind: 10,
            pid: TARGET_PID,
            point: Some((3.0, 4.0)),
            end_point: Some((5.0, 6.0)),
            show_overlay: false,
        },
        |_point| {},
    );

    // Assert
    assert_eq!(markers.len(), 1);
    assert_eq!(
        result,
        Some(LastActionMarker {
            kind: 10,
            pid: TARGET_PID,
            point: (3.0, 4.0),
            end_point: Some((5.0, 6.0)),
        })
    );
    assert_eq!(markers.get(&TARGET_PID), result.as_ref());
}

#[test]
fn test_select_text_record_action_without_overlay_skips_overlay_callback() {
    // Arrange
    let mut markers = HashMap::new();
    let called = Cell::new(false);

    // Act
    let result = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind: 10,
            pid: TARGET_PID,
            point: Some((1.0, 2.0)),
            end_point: None,
            show_overlay: false,
        },
        |_point| called.set(true),
    );

    // Assert
    assert_eq!(result.map(|marker| marker.kind), Some(10));
    assert!(!called.get());
}

#[test]
fn test_select_text_record_action_without_point_skips_storage() {
    // Arrange
    let mut markers = HashMap::new();
    let called = Cell::new(false);

    // Act
    let result = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind: 10,
            pid: TARGET_PID,
            point: None,
            end_point: None,
            show_overlay: true,
        },
        |_point| called.set(true),
    );

    // Assert
    assert_eq!(result, None);
    assert!(markers.is_empty());
    assert!(!called.get());
}

#[test]
fn test_select_text_range_for_finds_first_match() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::Text);

    // Act
    let range = text_selection_range("hello world hello", &selection);

    // Assert
    assert_eq!(range, Some((0, 5)));
}

#[test]
fn test_select_text_range_for_uses_prefix_to_pick_occurrence() {
    // Arrange
    let selection = selection_with("X", Some("def "), None, Selection::Text);

    // Act
    let range = text_selection_range("abc X def X ghi", &selection);

    // Assert
    assert_eq!(range, Some((10, 1)));
}

#[test]
fn test_select_text_range_for_uses_suffix_to_pick_occurrence() {
    // Arrange
    let selection = selection_with("X", None, Some(" ghi"), Selection::Text);

    // Act
    let range = text_selection_range("abc X def X ghi", &selection);

    // Assert
    assert_eq!(range, Some((10, 1)));
}

#[test]
fn test_select_text_range_for_cursor_before_has_zero_length_at_start() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::CursorBefore);

    // Act
    let range = text_selection_range("say hello", &selection);

    // Assert
    assert_eq!(range, Some((4, 0)));
}

#[test]
fn test_select_text_range_for_cursor_after_has_zero_length_at_end() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::CursorAfter);

    // Act
    let range = text_selection_range("say hello", &selection);

    // Assert
    assert_eq!(range, Some((9, 0)));
}

#[test]
fn test_select_text_range_for_uses_utf16_offsets_with_emoji() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::Text);

    // Act
    let range = text_selection_range("😀 hello", &selection);

    // Assert
    assert_eq!(range, Some((3, 5)));
}

#[test]
fn test_select_text_range_for_no_match_returns_none() {
    // Arrange
    let selection = selection_with("absent", None, None, Selection::Text);

    // Act
    let range = text_selection_range("hello world", &selection);

    // Assert
    assert_eq!(range, None);
}

#[test]
fn test_select_text_range_for_empty_text_returns_none() {
    // Arrange
    let selection = selection_with("", None, None, Selection::Text);

    // Act
    let range = text_selection_range("hello", &selection);

    // Assert
    assert_eq!(range, None);
}

#[test]
fn test_select_text_range_for_prefix_before_start_returns_none() {
    // Arrange
    let selection = selection_with("hello", Some("x"), None, Selection::Text);

    // Act
    let range = text_selection_range("hello", &selection);

    // Assert
    assert_eq!(range, None);
}

#[test]
fn test_select_text_range_for_missing_prefix_returns_none() {
    // Arrange
    let selection = selection_with("hello", Some("xx"), None, Selection::Text);

    // Act
    let range = text_selection_range("say hello", &selection);

    // Assert
    assert_eq!(range, None);
}

#[test]
fn test_select_text_range_for_missing_suffix_returns_none() {
    // Arrange
    let selection = selection_with("hello", None, Some("xx"), Selection::Text);

    // Act
    let range = text_selection_range("say hello", &selection);

    // Assert
    assert_eq!(range, None);
}

#[test]
fn test_select_text_with_success_writes_range_and_returns_text() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::Text);
    let written = Cell::new((0_isize, 0_isize));

    // Act
    let result = select_text_with(
        &selection,
        &TextSelectBackend {
            read_value: || Some("hello world".to_owned()),
            set_range: |start, length| {
                written.set((start, length));
                Ok(())
            },
        },
    );

    // Assert
    assert_eq!(result, Ok("hello".to_owned()));
    assert_eq!(written.get(), (0, 5));
}

#[test]
fn test_select_text_with_cursor_after_writes_zero_length_range() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::CursorAfter);
    let written = Cell::new((0_isize, 0_isize));

    // Act
    let result = select_text_with(
        &selection,
        &TextSelectBackend {
            read_value: || Some("say hello".to_owned()),
            set_range: |start, length| {
                written.set((start, length));
                Ok(())
            },
        },
    );

    // Assert
    assert_eq!(result, Ok("hello".to_owned()));
    assert_eq!(written.get(), (9, 0));
}

#[test]
fn test_select_text_with_missing_value_returns_unavailable() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::Text);
    let set_called = Cell::new(false);

    // Act
    let result = select_text_with(
        &selection,
        &TextSelectBackend {
            read_value: || None,
            set_range: |_start, _length| {
                set_called.set(true);
                Ok(())
            },
        },
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert!(!set_called.get());
}

#[test]
fn test_select_text_with_no_match_returns_unavailable() {
    // Arrange
    let selection = selection_with("absent", None, None, Selection::Text);

    // Act
    let result = select_text_with(
        &selection,
        &TextSelectBackend {
            read_value: || Some("hello".to_owned()),
            set_range: |_start, _length| Ok(()),
        },
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_select_text_with_range_write_error_returns_error() {
    // Arrange
    let selection = selection_with("hello", None, None, Selection::Text);

    // Act
    let result = select_text_with(
        &selection,
        &TextSelectBackend {
            read_value: || Some("hello".to_owned()),
            set_range: |_start, _length| Err(PlatformError::Denied),
        },
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_select_text_range_arguments_converts_values() {
    // Act
    let valid = range_arguments(1, 2);
    let negative_start = range_arguments(-1, 2);
    let maximum = range_arguments(i64::MAX, 0);

    // Assert
    assert_eq!(valid, Some((1, 2)));
    assert_eq!(negative_start, Some((-1, 2)));
    assert_eq!(
        maximum,
        Some((isize::try_from(i64::MAX).unwrap_or(isize::MAX), 0))
    );
}

#[test]
fn test_select_text_anchor_passes_with_all_checks() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(TARGET_PID), eq(9_u32))
        .times(1)
        .returning(|_, _| Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(TARGET_PID), eq(Some(9_u32)), eq("shot"))
        .times(1)
        .returning(|_, _, _| Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(TARGET_PID), eq(Some(9_u32)))
        .times(1)
        .returning(|_, _| Ok(true));
    state.expect_geometry_available().times(0);

    // Act
    let result = prepare_select_text_anchor(TARGET_PID, Some(9), Some("shot"), &state);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_select_text_anchor_missing_window_returns_failure() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(TARGET_PID), eq(9_u32))
        .times(1)
        .returning(|_, _| Ok(false));
    state.expect_screenshot_current().times(0);
    state.expect_snapshot_available().times(0);

    // Act
    let result = prepare_select_text_anchor(TARGET_PID, Some(9), None, &state);

    // Assert
    assert_eq!(
        result.map(|failure| failure.to_string()).as_deref(),
        Some("window_id 9 is no longer available for pid 42")
    );
}

#[test]
fn test_select_text_anchor_stale_screenshot_returns_failure() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state.expect_window_exists().times(0);
    state
        .expect_screenshot_current()
        .with(eq(TARGET_PID), eq(None), eq("shot"))
        .times(1)
        .returning(|_, _, _| Ok(false));
    state.expect_snapshot_available().times(0);

    // Act
    let result = prepare_select_text_anchor(TARGET_PID, None, Some("shot"), &state);

    // Assert
    assert_eq!(
        result.map(|failure| failure.to_string()).as_deref(),
        Some("screenshot_id shot is stale; call get_app_state again")
    );
}

#[test]
fn test_select_text_anchor_missing_snapshot_returns_failure() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state.expect_window_exists().times(0);
    state.expect_screenshot_current().times(0);
    state
        .expect_snapshot_available()
        .with(eq(TARGET_PID), eq(None))
        .times(1)
        .returning(|_, _| Ok(false));

    // Act
    let result = prepare_select_text_anchor(TARGET_PID, None, None, &state);

    // Assert
    assert_eq!(
        result.map(|failure| failure.to_string()).as_deref(),
        Some("no snapshot is available for pid 42; call get_app_state first")
    );
}

#[test]
fn test_select_text_anchor_propagates_state_error() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(TARGET_PID), eq(9_u32))
        .times(1)
        .returning(|_, _| Err(cu_core::error::ToolFailure::preflight("listing failed")));
    state.expect_screenshot_current().times(0);
    state.expect_snapshot_available().times(0);

    // Act
    let result = prepare_select_text_anchor(TARGET_PID, Some(9), None, &state);

    // Assert
    assert_eq!(
        result.map(|failure| failure.to_string()).as_deref(),
        Some("listing failed")
    );
}

#[test]
fn test_select_text_mac_system_seams_degrade_typed() {
    // Arrange
    let host = MacSelectTextHost::system();

    // Act
    let node = host.cached_node(TARGET_PID, 1);
    let cached = host.cached_element(TARGET_PID, 1);
    let resolved = host.resolve_element(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 10);
    let selected = host.ax_select_text(TARGET_PID, ELEMENT, &selection());
    let ranged = host.ax_set_selected_text_range(TARGET_PID, ELEMENT, 1, 2);

    // Assert
    assert_eq!(node, CachedNodeLookup::MissingSnapshot);
    assert_eq!(cached, None);
    assert_eq!(resolved, Err("platform service unavailable".to_owned()));
    assert_eq!(selected, Err(PlatformError::Unavailable));
    assert_eq!(ranged, Err(PlatformError::Unavailable));
    assert!(format!("{host:?}").contains("MacSelectTextHost"));
}

#[test]
fn test_select_text_preferred_index_target_point_falls_back_on_nonfinite_y_and_height() {
    // Act
    let y_nan = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([10.0, f64::NAN, 100.0, 50.0]),
    );
    let height_inf = preferred_index_target_point(
        Some([5.0, 6.0]),
        Some([10.0, 20.0]),
        Some([10.0, 20.0, 100.0, f64::INFINITY]),
    );

    // Assert
    assert_eq!(y_nan, Some((10.0, 16.0)));
    assert_eq!(height_inf, Some((10.0, 16.0)));
}
