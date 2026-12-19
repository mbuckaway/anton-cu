// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `drag_paths` host seams (RE4 RT45).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use cu_core::input::drag_paths::{
    AnchorCheck, CursorPoint, CursorSample, DragPathsHost, ERROR_BUTTON_IN_WINDOW,
    ERROR_CURSOR_INTRUSION,
};
use cu_core::input::pending_writes::{Operation, PendingEditorWrites};
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::drag_paths::Path;

use super::{
    AnchorGeometry, AnchorRecord, AnchorStore, DragPathsSeams, MacDragPathsHost, anchor_check_with,
    clamp_scale_denominator, clear_screenshot_anchor, cursor_intrusion_in_window,
    cursor_sample_from, editor_write_scope, pending_editor_write_result, reanchor_on_ax_frame_with,
    record_screenshot_anchor, screenshot_anchor_record,
};

const TARGET_PID: i32 = 42;
const WINDOW_ID: u32 = 9;

fn path() -> Path {
    Path {
        hold_ms: None,
        points: vec![[1.0, 2.0], [3.0, 4.0]],
        step_ms: None,
        steps: None,
    }
}

fn sample() -> CursorSample {
    CursorSample {
        point: CursorPoint { x: 5.0, y: 6.0 },
        buttons: 0,
    }
}

fn counted_seams() -> (DragPathsSeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..11).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let env = next.next().unwrap_or_default();
    let permissions = next.next().unwrap_or_default();
    let anchor = next.next().unwrap_or_default();
    let clear = next.next().unwrap_or_default();
    let pending = next.next().unwrap_or_default();
    let frame = next.next().unwrap_or_default();
    let cursor = next.next().unwrap_or_default();
    let sleep = next.next().unwrap_or_default();
    let begin = next.next().unwrap_or_default();
    let end = next.next().unwrap_or_default();
    let deliver = next.next().unwrap_or_default();
    let seams = DragPathsSeams {
        env: Arc::new(move |_key| {
            env.fetch_add(1, Ordering::SeqCst);
            Some("value".to_owned())
        }),
        permissions_granted: Arc::new(move || {
            permissions.fetch_add(1, Ordering::SeqCst);
            true
        }),
        anchor_check: Arc::new(move |_pid, _window_id, _screenshot_id| {
            anchor.fetch_add(1, Ordering::SeqCst);
            AnchorCheck::Fresh {
                age: Duration::from_millis(5),
                window_present: true,
            }
        }),
        clear_anchor: Arc::new(move |_pid, _window_id| {
            clear.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        has_pending_editor_write: Arc::new(move |_pid, _window_id| {
            pending.fetch_add(1, Ordering::SeqCst);
            Some(false)
        }),
        window_frame: Arc::new(move |_pid, _window_id| {
            frame.fetch_add(1, Ordering::SeqCst);
            Some(WindowBounds {
                x: 1.0,
                y: 2.0,
                width: 30.0,
                height: 40.0,
            })
        }),
        cursor_sample: Arc::new(move || {
            cursor.fetch_add(1, Ordering::SeqCst);
            Some(sample())
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
        begin_activation: Arc::new(move |_pid| {
            begin.fetch_add(1, Ordering::SeqCst);
            true
        }),
        end_activation: Arc::new(move |_pid, _activated| {
            end.fetch_add(1, Ordering::SeqCst);
        }),
        deliver_stroke: Arc::new(move |_pid, _path| {
            deliver.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };
    (seams, counts)
}

#[test]
fn test_drag_paths_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacDragPathsHost::with_seams(seams);
    let stroke = path();

    // Act
    let env = host.env_value("KEY");
    let permissions = host.permissions_granted();
    let anchor = host.anchor_check(TARGET_PID, Some(WINDOW_ID), Some("shot-1".to_owned()));
    let cleared = host.clear_anchor(TARGET_PID, Some(WINDOW_ID));
    let pending = host.has_pending_editor_write(TARGET_PID, Some(WINDOW_ID));
    let frame = host.window_frame(TARGET_PID, Some(WINDOW_ID));
    let cursor = host.cursor_sample();
    host.sleep(Duration::from_millis(100));
    let began = host.begin_activation(TARGET_PID);
    host.end_activation(TARGET_PID, began);
    let delivered = host.deliver_stroke(TARGET_PID, &stroke);

    // Assert
    assert_eq!(env.as_deref(), Some("value"));
    assert!(permissions);
    assert_eq!(
        anchor,
        AnchorCheck::Fresh {
            age: Duration::from_millis(5),
            window_present: true,
        }
    );
    assert_eq!(cleared, Ok(()));
    assert_eq!(pending, Some(false));
    assert_eq!(
        frame,
        Some(WindowBounds {
            x: 1.0,
            y: 2.0,
            width: 30.0,
            height: 40.0,
        })
    );
    assert_eq!(cursor, Some(sample()));
    assert!(began);
    assert_eq!(delivered, Ok(()));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
}

#[test]
fn test_drag_paths_mac_host_system_degrades_typed() {
    // Arrange
    let host = MacDragPathsHost::system();

    // Act
    let anchor = host.anchor_check(TARGET_PID, Some(WINDOW_ID), None);
    let cleared = host.clear_anchor(TARGET_PID, Some(WINDOW_ID));
    let pending = host.has_pending_editor_write(TARGET_PID, Some(WINDOW_ID));
    let cursor = host.cursor_sample();
    host.sleep(Duration::ZERO);
    let began = host.begin_activation(0);
    host.end_activation(0, began);
    let delivered = host.deliver_stroke(TARGET_PID, &path());

    // Assert
    assert_eq!(anchor, AnchorCheck::Missing);
    assert_eq!(cleared, Ok(()));
    assert_eq!(pending, Some(false));
    assert_eq!(cursor, cursor_sample_from(crate::ffi::cursor_witness()));
    assert!(!began);
    assert_eq!(delivered, Err(PlatformError::Unavailable));
}

#[test]
fn test_drag_paths_mac_system_activation_rejects_non_positive_pid() {
    // Arrange / Act
    let began = super::system_begin_activation(0);

    // Assert
    assert!(!began);
}

fn bounds() -> WindowBounds {
    WindowBounds {
        x: 1.0,
        y: 2.0,
        width: 30.0,
        height: 40.0,
    }
}

fn sample_at(x: f64, y: f64, buttons: u32) -> CursorSample {
    CursorSample {
        point: CursorPoint { x, y },
        buttons,
    }
}

fn anchor_record(captured_at: Instant) -> AnchorRecord {
    AnchorRecord {
        captured_at,
        window_id: Some(WINDOW_ID),
        frame: bounds(),
        image: [600.0, 400.0],
    }
}

fn geometry() -> AnchorGeometry {
    AnchorGeometry {
        window_id: WINDOW_ID,
        window_origin: [10.0, 20.0],
        anchor_origin: [12.0, 24.0],
        size: [300.0, 200.0],
        image: [600.0, 400.0],
        scale: [0.5, 0.5],
        reanchored: false,
    }
}

#[test]
fn test_drag_paths_anchor_store_records_looks_up_and_clears() {
    // Arrange
    let store = AnchorStore::new();
    let record = anchor_record(Instant::now());

    // Act
    store.record(TARGET_PID, Some(WINDOW_ID), record);
    let seen = store.lookup(TARGET_PID, Some(WINDOW_ID));
    let cleared = store.clear(TARGET_PID, Some(WINDOW_ID));
    let after = store.lookup(TARGET_PID, Some(WINDOW_ID));

    // Assert
    assert_eq!(seen, Some(record));
    assert!(cleared);
    assert_eq!(after, None);
}

#[test]
fn test_drag_paths_anchor_store_missing_returns_none() {
    // Arrange
    let store = AnchorStore::new();

    // Act
    let lookup = store.lookup(TARGET_PID, Some(WINDOW_ID));
    let cleared = store.clear(TARGET_PID, Some(WINDOW_ID));

    // Assert
    assert_eq!(lookup, None);
    assert!(!cleared);
}

#[test]
fn test_drag_paths_anchor_check_with_missing_returns_missing() {
    // Act
    let check = anchor_check_with(None, Instant::now(), true);

    // Assert
    assert_eq!(check, AnchorCheck::Missing);
}

#[test]
fn test_drag_paths_anchor_check_with_record_returns_fresh_age() {
    // Arrange
    let captured = Instant::now();
    let record = anchor_record(captured);

    // Act
    let check = anchor_check_with(Some(&record), captured + Duration::from_millis(250), false);

    // Assert
    assert_eq!(
        check,
        AnchorCheck::Fresh {
            age: Duration::from_millis(250),
            window_present: false,
        }
    );
}

#[test]
fn test_drag_paths_anchor_check_with_earlier_now_saturates_age() {
    // Arrange
    let now = Instant::now();
    let record = anchor_record(now + Duration::from_secs(5));

    // Act
    let check = anchor_check_with(Some(&record), now, true);

    // Assert
    assert_eq!(
        check,
        AnchorCheck::Fresh {
            age: Duration::ZERO,
            window_present: true,
        }
    );
}

#[test]
fn test_drag_paths_clamp_scale_denominator_uses_subnormal_below_two() {
    // Act
    let small = clamp_scale_denominator(1.0);
    let zero = clamp_scale_denominator(0.0);
    let valid = clamp_scale_denominator(2.0);

    // Assert
    assert_eq!(small, f64::from_bits(1));
    assert_eq!(zero, f64::from_bits(1));
    assert_eq!(valid, 2.0);
}

#[test]
fn test_drag_paths_reanchor_skips_chromium() {
    // Arrange
    let logged = std::cell::Cell::new(false);

    // Act
    let result =
        reanchor_on_ax_frame_with(geometry(), true, Some([20.0, 30.0, 300.0, 200.0]), |_| {
            logged.set(true);
        });

    // Assert
    assert_eq!(result, geometry());
    assert!(!logged.get());
}

#[test]
fn test_drag_paths_reanchor_skips_missing_live_frame() {
    // Arrange
    let logged = std::cell::Cell::new(false);

    // Act
    let result = reanchor_on_ax_frame_with(geometry(), false, None, |_| {
        logged.set(true);
    });

    // Assert
    assert_eq!(result, geometry());
    assert!(!logged.get());
}

#[test]
fn test_drag_paths_reanchor_skips_size_change() {
    // Act
    let result =
        reanchor_on_ax_frame_with(geometry(), false, Some([20.0, 30.0, 310.0, 200.0]), |_| {});

    // Assert
    assert_eq!(result, geometry());
}

#[test]
fn test_drag_paths_reanchor_skips_origin_within_tolerance() {
    // Act
    let result =
        reanchor_on_ax_frame_with(geometry(), false, Some([11.0, 21.0, 300.0, 200.0]), |_| {});

    // Assert
    assert_eq!(result, geometry());
}

#[test]
fn test_drag_paths_reanchor_rehomes_origin_size_and_scale() {
    // Arrange
    let seen_log = std::cell::RefCell::new(String::new());

    // Act
    let result = reanchor_on_ax_frame_with(
        geometry(),
        false,
        Some([20.0, 30.0, 300.0, 200.0]),
        |message| *seen_log.borrow_mut() = message.to_owned(),
    );

    // Assert
    assert_eq!(result.window_origin, [20.0, 30.0]);
    assert_eq!(result.anchor_origin, [22.0, 34.0]);
    assert_eq!(result.size, [300.0, 200.0]);
    assert_eq!(result.scale, [0.5, 0.5]);
    assert!(result.reanchored);
    assert_eq!(
        seen_log.borrow().as_str(),
        "reanchor win=9 gc=(12,24) -> ax=(20,30)"
    );
}

#[test]
fn test_drag_paths_cursor_sample_from_witness_maps_point_and_buttons() {
    // Act
    let some = cursor_sample_from(Some((5.0, 6.0, 1)));
    let none = cursor_sample_from(None);

    // Assert
    assert_eq!(some, Some(sample_at(5.0, 6.0, 1)));
    assert_eq!(none, None);
}

#[test]
fn test_drag_paths_cursor_intrusion_pressed_inside_refuses() {
    // Arrange
    let previous = sample_at(0.0, 0.0, 0);
    let current = sample_at(5.0, 10.0, 1);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, Some(ERROR_BUTTON_IN_WINDOW));
}

#[test]
fn test_drag_paths_cursor_intrusion_pressed_outside_clears() {
    // Arrange
    let previous = sample_at(0.0, 0.0, 0);
    let current = sample_at(100.0, 100.0, 1);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, None);
}

#[test]
fn test_drag_paths_cursor_intrusion_moved_inside_refuses() {
    // Arrange
    let previous = sample_at(50.0, 50.0, 0);
    let current = sample_at(10.0, 10.0, 0);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, Some(ERROR_CURSOR_INTRUSION));
}

#[test]
fn test_drag_paths_cursor_intrusion_stationary_clears() {
    // Arrange
    let previous = sample_at(10.0, 10.0, 0);
    let current = sample_at(10.0, 10.0, 0);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, None);
}

#[test]
fn test_drag_paths_cursor_intrusion_missing_current_clears() {
    // Arrange
    let previous = sample_at(10.0, 10.0, 1);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), None, &bounds());

    // Assert
    assert_eq!(reason, None);
}

#[test]
fn test_drag_paths_cursor_intrusion_nan_previous_point_counts_as_moved() {
    // Arrange
    let previous = sample_at(f64::NAN, f64::NAN, 0);
    let current = sample_at(10.0, 10.0, 0);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, Some(ERROR_CURSOR_INTRUSION));
}

#[test]
fn test_drag_paths_editor_write_scope_builds_the_window_string() {
    // Act
    let some = editor_write_scope(TARGET_PID, Some(WINDOW_ID), 7);
    let none = editor_write_scope(TARGET_PID, None, 7);

    // Assert
    assert_eq!(some.pid, TARGET_PID);
    assert_eq!(some.window.as_deref(), Some("9"));
    assert_eq!(some.launch_date.to_bits(), 7);
    assert_eq!(none.window, None);
}

#[test]
fn test_drag_paths_pending_editor_write_result_detects_entry() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = editor_write_scope(TARGET_PID, Some(WINDOW_ID), 7);
    pending.record_unverified(scope.clone(), Operation::Other);

    // Act
    let result = pending_editor_write_result(&scope, &pending);

    // Assert
    assert_eq!(result, Some(true));
}

#[test]
fn test_drag_paths_pending_editor_write_result_empty_is_false() {
    // Arrange
    let pending = PendingEditorWrites::new();
    let scope = editor_write_scope(TARGET_PID, Some(WINDOW_ID), 7);

    // Act
    let result = pending_editor_write_result(&scope, &pending);

    // Assert
    assert_eq!(result, Some(false));
}

#[test]
fn test_drag_paths_record_screenshot_anchor_is_lookupable_and_clearable() {
    // Arrange
    let pid = 424_242;
    let frame = WindowBounds {
        x: 100.0,
        y: 200.0,
        width: 500.0,
        height: 400.0,
    };

    // Act
    record_screenshot_anchor(pid, Some(WINDOW_ID), frame, [1000.0, 800.0]);
    let recorded = screenshot_anchor_record(pid, Some(WINDOW_ID));
    clear_screenshot_anchor(pid, Some(WINDOW_ID));
    let cleared = screenshot_anchor_record(pid, Some(WINDOW_ID));

    // Assert
    assert!(matches!(
        recorded,
        Some(record) if record.window_id == Some(WINDOW_ID) && record.frame == frame && record.image == [1000.0, 800.0]
    ));
    assert_eq!(cleared, None);
}

#[test]
fn test_drag_paths_clamp_scale_denominator_rejects_nonfinite_values() {
    // Act
    let nan = clamp_scale_denominator(f64::NAN);
    let infinity = clamp_scale_denominator(f64::INFINITY);

    // Assert
    assert_eq!(nan, f64::from_bits(1));
    assert_eq!(infinity, f64::from_bits(1));
}

#[test]
fn test_drag_paths_cursor_intrusion_moved_outside_both_points_clears() {
    // Arrange
    let previous = sample_at(100.0, 100.0, 0);
    let current = sample_at(200.0, 200.0, 0);

    // Act
    let reason = cursor_intrusion_in_window(Some(&previous), Some(&current), &bounds());

    // Assert
    assert_eq!(reason, None);
}

#[test]
fn test_drag_paths_window_present_rejects_zero_window_and_invalid_pid() {
    // Act
    let zero_window = super::window_present(0, Some(0));
    let invalid_pid = super::window_present(0, None);

    // Assert
    assert!(!zero_window);
    assert!(!invalid_pid);
}
