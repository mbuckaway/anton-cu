// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `drag_paths` host seams (RE4 RT45).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::drag_paths::{AnchorCheck, CursorPoint, CursorSample, DragPathsHost};
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::drag_paths::Path;

use super::{DragPathsSeams, MacDragPathsHost};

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
    assert_eq!(anchor, AnchorCheck::Unmeasurable);
    assert_eq!(cleared, Err(PlatformError::Unavailable));
    assert_eq!(pending, None);
    assert_eq!(cursor, None);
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
