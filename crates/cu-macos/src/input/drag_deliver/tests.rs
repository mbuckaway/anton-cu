// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `drag` host seams and synthetic gate (RE4 RT44).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::drag::{DEFAULT_STEPS, DragHost, DragRequest, Point, WindowElement};
use cu_core::platform::{PlatformError, WindowBounds};

use super::{
    DragSeams, MacDragHost, SyntheticDragOps, deliver_bg_drag_with, deliver_synthetic_with,
    first_window_element, position_from_frame, role_at_point_with, set_ax_position_with,
    system_post_synthetic, window_bounds_from_windows,
};
use crate::ffi::RawAxWindow;

const TARGET_PID: i32 = 42;
const WINDOW_ID: u32 = 9;

fn request() -> DragRequest {
    DragRequest {
        pid: TARGET_PID,
        from: Point { x: 10.0, y: 20.0 },
        to: Point { x: 30.0, y: 40.0 },
        steps: DEFAULT_STEPS,
        window_id: Some(WINDOW_ID),
    }
}

fn raw_window(
    window_id: Option<u32>,
    position: Option<[f64; 2]>,
    size: Option<[f64; 2]>,
) -> RawAxWindow {
    RawAxWindow {
        window_id,
        subrole: None,
        title: None,
        position,
        size,
    }
}

fn counted_seams() -> (DragSeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..8).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let frame = next.next().unwrap_or_default();
    let role = next.next().unwrap_or_default();
    let ax_window = next.next().unwrap_or_default();
    let ax_position = next.next().unwrap_or_default();
    let set_position = next.next().unwrap_or_default();
    let sleep = next.next().unwrap_or_default();
    let location = next.next().unwrap_or_default();
    let post = next.next().unwrap_or_default();
    let seams = DragSeams {
        window_frame: Arc::new(move |_pid, _window_id| {
            frame.fetch_add(1, Ordering::SeqCst);
            Some(WindowBounds {
                x: 1.0,
                y: 2.0,
                width: 300.0,
                height: 200.0,
            })
        }),
        role_at_point: Arc::new(move |_pid, _point| {
            role.fetch_add(1, Ordering::SeqCst);
            Some("AXWindow".to_owned())
        }),
        ax_window: Arc::new(move |_pid| {
            ax_window.fetch_add(1, Ordering::SeqCst);
            Some(WindowElement(5))
        }),
        ax_position: Arc::new(move |_element| {
            ax_position.fetch_add(1, Ordering::SeqCst);
            Some(Point { x: 3.0, y: 4.0 })
        }),
        set_ax_position: Arc::new(move |_element, _point| {
            set_position.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
        window_location_available: Arc::new(move || {
            location.fetch_add(1, Ordering::SeqCst);
            true
        }),
        post_synthetic: Arc::new(move |_request| {
            post.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };
    (seams, counts)
}

#[test]
fn test_drag_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacDragHost::with_seams(seams);
    let drag_request = request();

    // Act
    let frame = host.window_frame(TARGET_PID, Some(WINDOW_ID));
    let role = host.role_at_point(TARGET_PID, Point { x: 10.0, y: 20.0 });
    let element = host.ax_window(TARGET_PID);
    let position = element.and_then(|element| host.ax_position(element));
    let set = host.set_ax_position(WindowElement(5), Point { x: 7.0, y: 8.0 });
    host.sleep(Duration::from_millis(50));
    let synthetic = host.synthetic_drag(&drag_request);

    // Assert
    assert_eq!(
        frame,
        Some(WindowBounds {
            x: 1.0,
            y: 2.0,
            width: 300.0,
            height: 200.0,
        })
    );
    assert_eq!(role.as_deref(), Some("AXWindow"));
    assert_eq!(element, Some(WindowElement(5)));
    assert_eq!(position, Some(Point { x: 3.0, y: 4.0 }));
    assert_eq!(set, Ok(()));
    assert_eq!(synthetic, Ok(()));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1, 1, 1, 1, 1, 1, 1, 1]);
}

#[test]
fn test_drag_mac_host_synthetic_drag_with_missing_skylight_gate_skips_post() {
    // Arrange
    let post_count = Arc::new(AtomicUsize::new(0));
    let post_counter = Arc::clone(&post_count);
    let seams = DragSeams {
        window_frame: Arc::new(|_, _| None),
        role_at_point: Arc::new(|_, _| None),
        ax_window: Arc::new(|_| None),
        ax_position: Arc::new(|_| None),
        set_ax_position: Arc::new(|_, _| Err(PlatformError::Unavailable)),
        sleep: Arc::new(|_| {}),
        window_location_available: Arc::new(|| false),
        post_synthetic: Arc::new(move |_| {
            post_counter.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };
    let host = MacDragHost::with_seams(seams);

    // Act
    let result = host.synthetic_drag(&request());

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(post_count.load(Ordering::SeqCst), 0);
}

#[test]
fn test_drag_mac_host_synthetic_drag_propagates_post_error() {
    // Arrange
    let seams = DragSeams {
        window_frame: Arc::new(|_, _| None),
        role_at_point: Arc::new(|_, _| None),
        ax_window: Arc::new(|_| None),
        ax_position: Arc::new(|_| None),
        set_ax_position: Arc::new(|_, _| Err(PlatformError::Unavailable)),
        sleep: Arc::new(|_| {}),
        window_location_available: Arc::new(|| true),
        post_synthetic: Arc::new(|_| Err(PlatformError::Denied)),
    };
    let host = MacDragHost::with_seams(seams);

    // Act
    let result = host.synthetic_drag(&request());

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_drag_deliver_synthetic_with_missing_gate_returns_unavailable_without_post() {
    // Arrange
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    let drag_request = request();

    // Act
    let result = deliver_synthetic_with(&drag_request, false, move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn test_drag_deliver_synthetic_with_available_gate_posts_request() {
    // Arrange
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    let drag_request = request();

    // Act
    let result = deliver_synthetic_with(&drag_request, true, move |seen| {
        counter.fetch_add(1, Ordering::SeqCst);
        if seen == &request() {
            Ok(())
        } else {
            Err(PlatformError::Denied)
        }
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_drag_deliver_synthetic_with_post_error_propagates() {
    // Arrange
    let drag_request = request();

    // Act
    let result = deliver_synthetic_with(&drag_request, true, |_| Err(PlatformError::TimedOut));

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_drag_deliver_window_bounds_from_windows_selects_explicit_window_id() {
    // Arrange
    let windows = vec![
        raw_window(Some(8), Some([1.0, 2.0]), Some([30.0, 40.0])),
        raw_window(Some(WINDOW_ID), Some([5.0, 6.0]), Some([300.0, 400.0])),
    ];

    // Act
    let bounds = window_bounds_from_windows(&windows, Some(WINDOW_ID));

    // Assert
    assert_eq!(
        bounds,
        Some(WindowBounds {
            x: 5.0,
            y: 6.0,
            width: 300.0,
            height: 400.0,
        })
    );
}

#[test]
fn test_drag_deliver_window_bounds_from_windows_uses_first_complete_window_without_id() {
    // Arrange
    let windows = vec![
        raw_window(Some(8), None, Some([30.0, 40.0])),
        raw_window(Some(9), Some([1.0, 2.0]), Some([30.0, 40.0])),
    ];

    // Act
    let bounds = window_bounds_from_windows(&windows, None);

    // Assert
    assert_eq!(
        bounds,
        Some(WindowBounds {
            x: 1.0,
            y: 2.0,
            width: 30.0,
            height: 40.0,
        })
    );
}

#[test]
fn test_drag_deliver_window_bounds_from_windows_returns_none_when_no_complete_window() {
    // Arrange
    let windows = vec![
        raw_window(None, Some([1.0, 2.0]), Some([30.0, 40.0])),
        raw_window(Some(WINDOW_ID), Some([1.0, 2.0]), None),
    ];

    // Act / Assert
    assert_eq!(window_bounds_from_windows(&windows, Some(WINDOW_ID)), None);
    assert_eq!(window_bounds_from_windows(&windows, None), None);
}

#[test]
fn test_drag_mac_host_system_degrades_missing_window_move_and_synthetic_typed() {
    // Arrange
    let host = MacDragHost::system();

    // Act
    let role = host.role_at_point(TARGET_PID, Point { x: 1.0, y: 2.0 });
    let element = host.ax_window(TARGET_PID);
    let position = host.ax_position(WindowElement(1));
    let set = host.set_ax_position(WindowElement(1), Point { x: 1.0, y: 2.0 });
    let synthetic = host.synthetic_drag(&request());

    // Assert
    assert_eq!(role, None);
    assert_eq!(element, None);
    assert_eq!(position, None);
    assert_eq!(set, Err(PlatformError::Unavailable));
    assert_eq!(synthetic, Err(PlatformError::Unavailable));
}

#[test]
fn test_drag_deliver_system_post_synthetic_returns_unavailable() {
    // Arrange
    let drag_request = request();

    // Act
    let result = system_post_synthetic(&drag_request);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_drag_deliver_role_at_point_with_returns_the_role() {
    // Arrange
    let point = Point { x: 4.0, y: 5.0 };

    // Act
    let role = role_at_point_with(point, |_| Some(7_u64), |_| Some("AXWindow".to_owned()));

    // Assert
    assert_eq!(role.as_deref(), Some("AXWindow"));
}

#[test]
fn test_drag_deliver_role_at_point_with_missing_element_returns_none() {
    // Arrange
    let point = Point { x: 4.0, y: 5.0 };

    // Act
    let role = role_at_point_with(point, |_| None::<u64>, |_| Some("AXWindow".to_owned()));

    // Assert
    assert_eq!(role, None);
}

#[test]
fn test_drag_deliver_role_at_point_with_missing_role_returns_none() {
    // Arrange
    let point = Point { x: 4.0, y: 5.0 };

    // Act
    let role = role_at_point_with(point, |_| Some(7_u64), |_| None);

    // Assert
    assert_eq!(role, None);
}

#[test]
fn test_drag_deliver_position_from_frame_returns_the_origin() {
    // Act
    let position = position_from_frame(Some([3.0, 4.0, 300.0, 200.0]));

    // Assert
    assert_eq!(position, Some(Point { x: 3.0, y: 4.0 }));
}

#[test]
fn test_drag_deliver_position_from_frame_missing_returns_none() {
    // Act
    let position = position_from_frame(None);

    // Assert
    assert_eq!(position, None);
}

#[test]
fn test_drag_deliver_first_window_element_returns_the_first_handle() {
    // Act
    let first = first_window_element(vec![WindowElement(3), WindowElement(4)]);
    let empty = first_window_element(Vec::new());

    // Assert
    assert_eq!(first, Some(WindowElement(3)));
    assert_eq!(empty, None);
}

#[test]
fn test_drag_deliver_set_ax_position_with_maps_the_point_and_error() {
    // Arrange
    let seen = std::cell::Cell::new([0.0, 0.0]);

    // Act
    let ok = set_ax_position_with(WindowElement(5), Point { x: 7.0, y: 8.0 }, |_, point| {
        seen.set(point);
        Ok(())
    });
    let failed = set_ax_position_with(WindowElement(5), Point { x: 1.0, y: 2.0 }, |_, _| {
        Err(PlatformError::Denied)
    });

    // Assert
    assert_eq!(ok, Ok(()));
    assert_eq!(seen.get(), [7.0, 8.0]);
    assert_eq!(failed, Err(PlatformError::Denied));
}

#[test]
fn test_drag_deliver_bg_drag_with_unavailable_gate_skips_callbacks() {
    // Arrange
    let calls = AtomicUsize::new(0);
    let ops = SyntheticDragOps {
        window_location_available: false,
        note_delivery: &|_pid| {
            calls.fetch_add(1, Ordering::SeqCst);
        },
        begin_activation: &|_pid| {
            calls.fetch_add(1, Ordering::SeqCst);
            true
        },
        end_activation: &|_pid, _activated| {
            calls.fetch_add(1, Ordering::SeqCst);
        },
        post: &|_request| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    };
    let drag_request = request();

    // Act
    let result = deliver_bg_drag_with(&drag_request, &ops);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_drag_deliver_bg_drag_with_runs_note_begin_post_end_in_order() {
    // Arrange
    use std::sync::Mutex;
    let order: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let activated = std::cell::Cell::new(false);
    let ops = SyntheticDragOps {
        window_location_available: true,
        note_delivery: &|_pid| {
            order
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("note");
        },
        begin_activation: &|_pid| {
            order
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("begin");
            true
        },
        end_activation: &|_pid, value| {
            activated.set(value);
            order
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("end");
        },
        post: &|_request| {
            order
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("post");
            Ok(())
        },
    };
    let drag_request = request();

    // Act
    let result = deliver_bg_drag_with(&drag_request, &ops);

    // Assert
    assert_eq!(result, Ok(()));
    assert!(activated.get());
    let seen = order
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_eq!(seen, vec!["note", "begin", "post", "end"]);
}

#[test]
fn test_drag_deliver_bg_drag_with_post_error_still_ends_activation() {
    // Arrange
    let ended = std::cell::Cell::new(false);
    let ops = SyntheticDragOps {
        window_location_available: true,
        note_delivery: &|_pid| {},
        begin_activation: &|_pid| true,
        end_activation: &|_pid, activated| {
            ended.set(activated);
        },
        post: &|_request| Err(PlatformError::Denied),
    };
    let drag_request = request();

    // Act
    let result = deliver_bg_drag_with(&drag_request, &ops);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert!(ended.get());
}
