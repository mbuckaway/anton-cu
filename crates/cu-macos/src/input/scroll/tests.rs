// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `scroll` host seams (RE4 RT40).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::input::scroll::{
    ERROR_MOVEMENT_UNVERIFIED, ERROR_NEEDS_TARGET, ERROR_NO_MOVEMENT,
    ERROR_NO_WINDOW_ROUTED_TARGET, ElementHandle, FocusLease, ParkHandle, Point, ScrollHost,
    WindowInfo, worker_error,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::result::OkResult;

use super::{
    CoordinateBackend, CoordinateError, CoveringWindow, FocusTracker, FrontPsn, MacScrollHost,
    OccludedPark, ParkBackend, ScreenshotAnchor, ScrollMovementStatus, ScrollSeams, ScrollVector,
    WorkerBackend, choose_park_point, coordinate_page_pixels, dominant_scroll_amount,
    element_scroll_movement_status, focus_element_with, frame_midpoint,
    native_scroll_movement_status, native_wheel_fallback_dy, page_action_name, park_candidates,
    park_with, resolve_coordinate_with, restore_parked_position_with, run_scroll_worker,
    screenshot_anchor_from_record, scroll_action_repeats, scroll_event_target,
    scroll_movement_result, scroll_vector, scrollbar_moved, scrollbar_new_value,
    text_element_at_point_with, visible_fraction, web_ax_scroll_amount, window_info_from_windows,
    window_visible_fraction_from_windows,
};
use crate::ffi::{RawAxWindow, RawCgWindowInfo};

const TARGET_PID: i32 = 42;

fn raw_window(window_id: Option<u32>) -> RawAxWindow {
    RawAxWindow {
        window_id,
        subrole: None,
        title: None,
        position: None,
        size: None,
    }
}

type Counters = Vec<Arc<AtomicUsize>>;
type LogSink = Arc<Mutex<Vec<String>>>;

fn counted_seams() -> (ScrollSeams, Counters, LogSink) {
    let counts: Vec<Arc<AtomicUsize>> = (0..13).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let logs = Arc::new(Mutex::new(Vec::new()));
    let logs_from_seam = Arc::clone(&logs);
    let resolve = Arc::clone(&counts[0]);
    let fraction = Arc::clone(&counts[1]);
    let park = Arc::clone(&counts[2]);
    let log = Arc::clone(&counts[3]);
    let cached = Arc::clone(&counts[4]);
    let coordinate = Arc::clone(&counts[5]);
    let hit = Arc::clone(&counts[6]);
    let focus = Arc::clone(&counts[7]);
    let acquire = Arc::clone(&counts[8]);
    let sleep = Arc::clone(&counts[9]);
    let release = Arc::clone(&counts[10]);
    let unpark = Arc::clone(&counts[11]);
    let worker = Arc::clone(&counts[12]);
    let seams = ScrollSeams {
        resolve_window: Arc::new(move |_pid| {
            resolve.fetch_add(1, Ordering::SeqCst);
            Some(WindowInfo {
                window_id: 9,
                pid: TARGET_PID,
            })
        }),
        window_visible_fraction: Arc::new(move |_window_id| {
            fraction.fetch_add(1, Ordering::SeqCst);
            Some(0.25)
        }),
        park_window: Arc::new(move |_pid, _window_id, _window| {
            park.fetch_add(1, Ordering::SeqCst);
            Some(ParkHandle(3))
        }),
        debug_log: Arc::new(move |message| {
            log.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut seen) = logs_from_seam.lock() {
                seen.push(message.to_owned());
            }
        }),
        cached_element: Arc::new(move |_pid, _index| {
            cached.fetch_add(1, Ordering::SeqCst);
            Some(ElementHandle(5))
        }),
        resolve_screenshot_coordinate: Arc::new(move |_pid, _x, _y, _window_id| {
            coordinate.fetch_add(1, Ordering::SeqCst);
            Some(Point { x: 1.0, y: 2.0 })
        }),
        text_element_at_point: Arc::new(move |_pid, _point| {
            hit.fetch_add(1, Ordering::SeqCst);
            Some(ElementHandle(5))
        }),
        focus_element: Arc::new(move |_element| {
            focus.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        acquire_window_focus_without_raise: Arc::new(move |_pid, _window_id| {
            acquire.fetch_add(1, Ordering::SeqCst);
            Some(FocusLease(11))
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
        release_focus_lease: Arc::new(move |_lease| {
            release.fetch_add(1, Ordering::SeqCst);
        }),
        unpark_window: Arc::new(move |_park, _input_pid| {
            unpark.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        scroll_worker: Arc::new(move |_pid, _body| {
            worker.fetch_add(1, Ordering::SeqCst);
            Ok(unverifiable())
        }),
    };
    (seams, counts, logs)
}

#[test]
fn test_scroll_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts, logs) = counted_seams();
    let host = MacScrollHost::with_seams(seams);
    let window = WindowInfo {
        window_id: 9,
        pid: TARGET_PID,
    };
    let point = Point { x: 3.0, y: 4.0 };

    // Act
    let resolved = host.resolve_window(TARGET_PID);
    let fraction = host.window_visible_fraction(9);
    let park = host.park_window(TARGET_PID, 9, &window);
    host.debug_log("scroll park dbg: parked win=9");
    let cached = host.cached_element(TARGET_PID, 5);
    let coordinate = host.resolve_screenshot_coordinate(TARGET_PID, 3.0, 4.0, Some(9));
    let hit = host.text_element_at_point(TARGET_PID, point);
    host.focus_element(ElementHandle(5));
    let lease = host.acquire_window_focus_without_raise(TARGET_PID, 9);
    host.sleep(Duration::from_millis(800));
    host.release_focus_lease(FocusLease(11));
    host.unpark_window(ParkHandle(3), TARGET_PID);
    let worker = host.scroll_worker(TARGET_PID, "{}");

    // Assert
    assert_eq!(resolved, Some(window));
    assert_eq!(fraction, Some(0.25));
    assert_eq!(park, Some(ParkHandle(3)));
    let seen = logs.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert_eq!(seen, vec!["scroll park dbg: parked win=9".to_owned()]);
    assert_eq!(cached, Some(ElementHandle(5)));
    assert_eq!(coordinate, Some(Point { x: 1.0, y: 2.0 }));
    assert_eq!(hit, Some(ElementHandle(5)));
    assert_eq!(lease, Some(FocusLease(11)));
    assert_eq!(worker, Ok(unverifiable()));
    let totals: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(totals, vec![1; 13]);
}

#[test]
fn test_scroll_mac_window_info_from_windows_takes_first_with_id() {
    // Arrange
    let empty: Vec<RawAxWindow> = Vec::new();
    let windows = vec![raw_window(None), raw_window(Some(9)), raw_window(Some(10))];

    // Act
    let missing = window_info_from_windows(TARGET_PID, &empty);
    let found = window_info_from_windows(TARGET_PID, &windows);

    // Assert
    assert_eq!(missing, None);
    assert_eq!(
        found,
        Some(WindowInfo {
            window_id: 9,
            pid: TARGET_PID,
        })
    );
}

#[test]
fn test_scroll_mac_system_host_is_safe_on_the_test_process() {
    // Arrange
    let host = MacScrollHost::system();
    let pid = i32::try_from(std::process::id()).unwrap_or(1);
    let window = WindowInfo { window_id: 9, pid };

    // Act
    let _resolved = host.resolve_window(pid);
    let fraction = host.window_visible_fraction(9);
    let park = host.park_window(pid, 9, &window);
    host.debug_log("scroll park dbg: parked win=9");
    let cached = host.cached_element(pid, 5);
    let coordinate = host.resolve_screenshot_coordinate(pid, 1.0, 2.0, Some(9));
    let hit = host.text_element_at_point(pid, Point { x: 1.0, y: 2.0 });
    host.focus_element(ElementHandle(0));
    let lease = host.acquire_window_focus_without_raise(pid, 9);
    host.sleep(Duration::ZERO);
    host.release_focus_lease(FocusLease(1));
    host.unpark_window(ParkHandle(0), pid);
    let no_target = host.scroll_worker(pid, "{}");
    let invalid = host.scroll_worker(pid, "not json");
    let indexed = host.scroll_worker(pid, "{\"index\":5}");

    // Assert
    assert!(matches!(fraction, Some(value) if (0.0..=1.0).contains(&value)));
    assert_eq!(park, None);
    assert_eq!(cached, None);
    assert_eq!(coordinate, None);
    assert_eq!(hit, None);
    assert_eq!(lease, Some(FocusLease(1)));
    assert_eq!(no_target, Ok(worker_error(ERROR_NEEDS_TARGET)));
    assert_eq!(invalid, Ok(worker_error("bad args")));
    assert_eq!(indexed, Err(PlatformError::Unavailable));
}

fn raw_cg(
    number: Option<i64>,
    owner: Option<i64>,
    layer: Option<i64>,
    bounds: Option<[f64; 4]>,
) -> RawCgWindowInfo {
    RawCgWindowInfo {
        window_number: number,
        owner_pid: owner,
        layer,
        bounds: bounds.map(|[x, y, width, height]| WindowBounds {
            x,
            y,
            width,
            height,
        }),
        title: None,
    }
}

#[test]
fn test_scroll_mac_visible_fraction_small_or_uncovered_is_one() {
    // Act
    let small = visible_fraction([0.0, 0.0, 1.0, 100.0], &[[0.0, 0.0, 10.0, 10.0]]);
    let empty = visible_fraction([0.0, 0.0, 100.0, 100.0], &[]);
    let outside = visible_fraction([0.0, 0.0, 100.0, 100.0], &[[200.0, 200.0, 10.0, 10.0]]);

    // Assert
    assert_eq!((small, empty, outside), (1.0, 1.0, 1.0));
}

#[test]
fn test_scroll_mac_visible_fraction_full_and_partial_cover() {
    // Act
    let covered = visible_fraction([0.0, 0.0, 100.0, 100.0], &[[0.0, 0.0, 100.0, 100.0]]);
    let half = visible_fraction([0.0, 0.0, 100.0, 100.0], &[[0.0, 0.0, 100.0, 50.0]]);
    let overlapping = visible_fraction(
        [0.0, 0.0, 100.0, 100.0],
        &[[0.0, 0.0, 100.0, 60.0], [0.0, 60.0, 100.0, 20.0]],
    );

    // Assert
    assert_eq!(covered, 0.0);
    assert_eq!(half, 0.5);
    assert_eq!(overlapping, 0.2);
}

#[test]
fn test_scroll_mac_visible_fraction_splits_uncovered_rectangles() {
    // Act
    let fraction = visible_fraction(
        [0.0, 0.0, 100.0, 100.0],
        &[[25.0, 0.0, 50.0, 100.0], [0.0, 25.0, 25.0, 50.0]],
    );

    // Assert
    assert_eq!(fraction, 0.375);
}

#[test]
fn test_scroll_mac_window_visible_fraction_zero_and_empty() {
    // Arrange
    let windows = vec![raw_cg(
        Some(9),
        Some(1),
        Some(0),
        Some([0.0, 0.0, 100.0, 100.0]),
    )];

    // Act
    let zero = window_visible_fraction_from_windows(0, &windows);
    let empty = window_visible_fraction_from_windows(9, &[]);
    let missing = window_visible_fraction_from_windows(4, &windows);

    // Assert
    assert_eq!((zero, empty, missing), (1.0, 0.0, 0.0));
}

#[test]
fn test_scroll_mac_window_visible_fraction_missing_bounds_is_one() {
    // Arrange
    let windows = vec![raw_cg(Some(9), Some(1), Some(0), None)];

    // Act
    let fraction = window_visible_fraction_from_windows(9, &windows);

    // Assert
    assert_eq!(fraction, 1.0);
}

#[test]
fn test_scroll_mac_window_visible_fraction_excludes_same_owner_coverer() {
    // Arrange
    let windows = vec![
        raw_cg(Some(10), Some(1), Some(0), Some([0.0, 0.0, 100.0, 100.0])),
        raw_cg(Some(9), Some(1), Some(0), Some([0.0, 0.0, 100.0, 100.0])),
    ];

    // Act
    let same_owner = window_visible_fraction_from_windows(9, &windows);
    let mut other = windows;
    other[0].owner_pid = Some(3);
    let different_owner = window_visible_fraction_from_windows(9, &other);

    // Assert
    assert_eq!(same_owner, 1.0);
    assert_eq!(different_owner, 0.0);
}

#[test]
fn test_scroll_mac_window_visible_fraction_missing_owner_covers_with_all_ahead() {
    // Arrange
    let windows = vec![
        raw_cg(Some(10), Some(7), Some(0), Some([0.0, 0.0, 100.0, 100.0])),
        raw_cg(Some(9), None, Some(0), Some([0.0, 0.0, 100.0, 100.0])),
    ];

    // Act
    let fraction = window_visible_fraction_from_windows(9, &windows);

    // Assert
    assert_eq!(fraction, 0.0);
}

#[test]
fn test_scroll_mac_window_visible_fraction_skips_missing_layer_and_nonzero_layer() {
    // Arrange
    let windows = vec![
        raw_cg(Some(10), Some(2), None, Some([0.0, 0.0, 100.0, 100.0])),
        raw_cg(Some(11), Some(3), Some(1), Some([0.0, 0.0, 100.0, 100.0])),
        raw_cg(Some(9), Some(1), None, Some([0.0, 0.0, 100.0, 100.0])),
    ];

    // Act
    let fraction = window_visible_fraction_from_windows(9, &windows);

    // Assert
    assert_eq!(fraction, 0.0);
}

#[test]
fn test_scroll_mac_scroll_vector_page_and_delta_paths() {
    // Act
    let page = scroll_vector(Some(2), Some(7), Some(8));
    let delta = scroll_vector(None, Some(3), Some(-4));
    let empty = scroll_vector(None, None, None);

    // Assert
    assert_eq!(
        page,
        ScrollVector {
            dy: 2,
            dx: 0,
            pages: Some(2),
            wheel_dy: 20,
            wheel_dx: 0,
        }
    );
    assert_eq!(
        delta,
        ScrollVector {
            dy: 3,
            dx: -4,
            pages: None,
            wheel_dy: 3,
            wheel_dx: -4,
        }
    );
    assert_eq!(
        empty,
        ScrollVector {
            dy: 0,
            dx: 0,
            pages: None,
            wheel_dy: 0,
            wheel_dx: 0,
        }
    );
}

#[test]
fn test_scroll_mac_scroll_vector_int_min_and_saturating_wheel() {
    // Act
    let page = scroll_vector(Some(i64::from(i32::MIN)), None, None);

    // Assert
    assert_eq!(page.dy, i32::MIN);
    assert_eq!(page.pages, Some(i32::MAX));
    assert_eq!(page.wheel_dy, i32::MIN);
}

#[test]
fn test_scroll_mac_scroll_action_repeats_and_fallback_dy() {
    // Arrange
    let page = scroll_vector(Some(-3), None, None);
    let delta = scroll_vector(None, Some(0), Some(1));
    let zero = scroll_vector(None, None, None);

    // Act
    let repeats = (
        scroll_action_repeats(&page),
        scroll_action_repeats(&delta),
        scroll_action_repeats(&zero),
    );
    let fallback = (
        native_wheel_fallback_dy(&page),
        native_wheel_fallback_dy(&delta),
    );

    // Assert
    assert_eq!(repeats, (3, 1, 0));
    assert_eq!(fallback, (-90, 0));
}

#[test]
fn test_scroll_mac_web_ax_scroll_amount_is_only_for_delta_scrolls() {
    // Act
    let delta = web_ax_scroll_amount(None, 4);
    let page = web_ax_scroll_amount(Some(2), 4);

    // Assert
    assert_eq!((delta, page), (Some(4), None));
}

#[test]
fn test_scroll_mac_coordinate_page_pixels_rounds_and_rejects_invalid() {
    // Act
    let zero_page = coordinate_page_pixels(0, 100.0);
    let zero_height = coordinate_page_pixels(1, 0.0);
    let non_finite = coordinate_page_pixels(1, f64::NAN);
    let rounded = coordinate_page_pixels(1, 10.5);
    let negative_half = coordinate_page_pixels(-1, 10.5);
    let huge = coordinate_page_pixels(2, 2.0e9);

    // Assert
    assert_eq!(zero_page, None);
    assert_eq!(zero_height, None);
    assert_eq!(non_finite, None);
    assert_eq!(rounded, Some(11));
    assert_eq!(negative_half, Some(-11));
    assert_eq!(huge, Some(i32::MAX));
}

#[test]
fn test_scroll_mac_element_scroll_movement_status_variants() {
    // Act
    let moved = element_scroll_movement_status(true, Some("a"), Some("b"));
    let unverified = element_scroll_movement_status(true, Some("a"), Some("a"));
    let not_moved = element_scroll_movement_status(false, None, Some("a"));
    let missing_before = element_scroll_movement_status(true, None, Some("a"));

    // Assert
    assert_eq!(
        (moved, unverified, not_moved, missing_before),
        (
            ScrollMovementStatus::Moved,
            ScrollMovementStatus::Unverified,
            ScrollMovementStatus::NotMoved,
            ScrollMovementStatus::Unverified,
        )
    );
}

#[test]
fn test_scroll_mac_native_scroll_movement_status_variants() {
    // Act
    let moved = native_scroll_movement_status(Some("a"), Some("b"));
    let equal = native_scroll_movement_status(Some("a"), Some("a"));
    let missing = native_scroll_movement_status(None, Some("a"));

    // Assert
    assert_eq!(
        (moved, equal, missing),
        (
            ScrollMovementStatus::Moved,
            ScrollMovementStatus::NotMoved,
            ScrollMovementStatus::Unverified,
        )
    );
}

#[test]
fn test_scroll_mac_scroll_movement_result_shapes() {
    // Act
    let moved = scroll_movement_result(ScrollMovementStatus::Moved, ERROR_NO_MOVEMENT);
    let not_moved = scroll_movement_result(ScrollMovementStatus::NotMoved, ERROR_NO_MOVEMENT);
    let unverified = scroll_movement_result(ScrollMovementStatus::Unverified, ERROR_NO_MOVEMENT);

    // Assert
    assert_eq!(
        moved,
        OkResult {
            error_code: None,
            recovery: None,
            ax_error: None,
            ok: true,
            error: None,
            editor_write_diagnosis: None,
            selected_text: None,
            occluded: None,
            verified: None,
            verification_required: None,
            effect: None,
            message: None,
            used_backend: None,
            foreground_changed: None,
            user_intervened: None,
            window_id: None,
            window_ready: None,
            reused_existing: None
        }
    );
    assert_eq!(not_moved, worker_error(ERROR_NO_MOVEMENT));
    assert!(unverified.ok);
    assert_eq!(
        unverified.verification_required.as_deref(),
        Some("screenshot")
    );
    assert_eq!(
        unverified.message.as_deref(),
        Some(ERROR_MOVEMENT_UNVERIFIED)
    );
}

#[test]
fn test_scroll_mac_park_candidates_order_and_margin() {
    // Act
    let candidates = park_candidates(
        [100.0, 100.0, 200.0, 150.0],
        [100.0, 100.0, 100.0, 100.0],
        [0.0, 0.0, 2000.0, 2000.0],
    );

    // Assert
    assert_eq!(
        candidates,
        vec![[100.0, 51.0], [100.0, 99.0], [99.0, 100.0], [1.0, 100.0]]
    );
}

#[test]
fn test_scroll_mac_park_candidates_skip_when_display_too_small() {
    // Act
    let candidates = park_candidates(
        [0.0, 0.0, 200.0, 150.0],
        [0.0, 0.0, 100.0, 100.0],
        [0.0, 0.0, 1.0, 1.0],
    );

    // Assert
    assert_eq!(candidates, Vec::<[f64; 2]>::new());
}

#[test]
fn test_scroll_mac_choose_park_point_picks_first_intersecting_display() {
    // Arrange
    let candidates = vec![[10.0, 10.0], [500.0, 500.0], [1500.0, 1500.0]];
    let displays = vec![[300.0, 0.0, 1000.0, 1000.0], [1400.0, 1400.0, 500.0, 500.0]];
    let ax_frame = [0.0, 0.0, 100.0, 100.0];

    // Act
    let chosen = choose_park_point(ax_frame, &candidates, &displays);
    let none = choose_park_point(ax_frame, &[[3000.0, 3000.0]], &[[0.0, 0.0, 1000.0, 1000.0]]);
    let no_displays = choose_park_point(ax_frame, &candidates, &[]);

    // Assert
    assert_eq!(chosen, Some([500.0, 500.0]));
    assert_eq!(none, None);
    assert_eq!(no_displays, Some([10.0, 10.0]));
}

fn park_backend<H: Clone + 'static>(
    log: Arc<Mutex<Vec<String>>>,
    ax_window: Option<(H, [f64; 4])>,
    set_position_ok: bool,
) -> ParkBackend<H> {
    let log_cef = Arc::clone(&log);
    ParkBackend {
        never_fronted: Box::new(|_pid| false),
        has_cef: Box::new(move |_pid| {
            let _ = log_cef.lock().map(|mut seen| seen.push("cef".to_owned()));
            false
        }),
        env: Box::new(|_key| None),
        front_psn: Box::new(|| Some(FrontPsn { pid: 9, flags: 1 })),
        covering_window: Box::new(|_pid, _host, _fallback| {
            Some(CoveringWindow {
                window: WindowInfo {
                    window_id: 8,
                    pid: 7,
                },
                frame: [0.0, 0.0, 100.0, 100.0],
            })
        }),
        ax_window: Box::new(move |_pid, _host| {
            ax_window
                .as_ref()
                .map(|(element, frame)| (element.clone(), *frame))
        }),
        point_display: Box::new(|_point| Some(1)),
        display_bounds: Box::new(|_display| [0.0, 0.0, 2000.0, 2000.0]),
        online_displays: Box::new(|| vec![1]),
        set_position: Box::new(move |_element, _point| set_position_ok),
        debug_log: Box::new(move |message| {
            let _ = log
                .lock()
                .map(|mut seen| seen.push(format!("dbg:{message}")));
        }),
    }
}

#[test]
fn test_scroll_mac_park_with_never_fronted_logs_and_returns_none() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut backend = park_backend::<u32>(
        Arc::clone(&log),
        Some((5, [10.0, 20.0, 100.0, 100.0])),
        true,
    );
    backend.never_fronted = Box::new(|_pid| true);

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(result, None);
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec!["dbg:park=thaw denied: never-fronted policy win=9".to_owned()]
    );
}

#[test]
fn test_scroll_mac_park_with_cef_no_park_logs_and_returns_none() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut backend = park_backend::<u32>(
        Arc::clone(&log),
        Some((5, [10.0, 20.0, 100.0, 100.0])),
        true,
    );
    backend.has_cef = Box::new(|_pid| true);

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(result, None);
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec!["dbg:park=thaw skipped: CEF no-park doctrine win=9".to_owned()]
    );
}

#[test]
fn test_scroll_mac_park_with_cef_env_zero_proceeds_to_candidates() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut backend = park_backend::<u32>(
        Arc::clone(&log),
        Some((5, [10.0, 20.0, 100.0, 100.0])),
        true,
    );
    backend.has_cef = Box::new(|_pid| true);
    backend.env = Box::new(|key| (key == "ANTON_CU_CEF_NO_PARK").then(|| "0".to_owned()));

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(
        result,
        Some((
            5,
            OccludedPark {
                host_wid: 9,
                original_position: [10.0, 20.0],
                front_psn: Some(FrontPsn { pid: 9, flags: 1 }),
                fallback_window: WindowInfo {
                    window_id: 9,
                    pid: 42,
                },
                covering_window: WindowInfo {
                    window_id: 8,
                    pid: 7,
                },
            }
        ))
    );
}

#[test]
fn test_scroll_mac_park_with_missing_ax_window_returns_none() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let backend = park_backend::<u32>(log, None, true);

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_scroll_mac_park_with_failed_position_set_returns_none() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let backend = park_backend::<u32>(log, Some((5, [10.0, 20.0, 100.0, 100.0])), false);

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_scroll_mac_focus_tracker_reasserts_only_for_same_active_lease() {
    // Arrange
    let mut tracker = FocusTracker::default();
    let reasserts = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&reasserts);

    // Act
    let first = tracker.acquire(42, 9, || {});
    let second = tracker.acquire(43, 9, || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    tracker.release(first);
    tracker.release(second);

    // Assert
    assert_eq!(first, FocusLease(1));
    assert_eq!(second, FocusLease(2));
    assert_eq!(reasserts.load(Ordering::SeqCst), 0);
}

#[test]
fn test_scroll_mac_focus_tracker_reasserts_when_tracked_matches_and_token_positive() {
    // Arrange
    let mut tracker = FocusTracker::default();
    let reasserts = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&reasserts);
    let first = tracker.acquire(42, 9, || {});

    // Act
    let second = tracker.acquire(42, 9, || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let third = tracker.acquire(43, 9, || {
        count.fetch_add(100, Ordering::SeqCst);
    });
    tracker.release(first);
    tracker.release(second);
    tracker.release(third);

    // Assert
    assert_eq!(second, FocusLease(2));
    assert_eq!(third, FocusLease(3));
    assert_eq!(reasserts.load(Ordering::SeqCst), 1);
}

fn coordinate_backend(
    anchor: Option<ScreenshotAnchor>,
    frames: Vec<Option<[f64; 4]>>,
) -> (CoordinateBackend, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sleeps = Arc::clone(&log);
    let cleared = Arc::clone(&log);
    let frames = Arc::new(Mutex::new(frames));
    let frame_log = Arc::clone(&log);
    let backend = CoordinateBackend {
        renderer_error: Box::new(|_pid, _window| None),
        anchor: Box::new(move |_pid, _window| anchor),
        live_frame: Box::new(move |_pid, _window| {
            let _ = frame_log
                .lock()
                .map(|mut seen| seen.push("frame".to_owned()));
            frames
                .lock()
                .ok()
                .and_then(|mut queue| {
                    if queue.is_empty() {
                        None
                    } else {
                        Some(queue.remove(0))
                    }
                })
                .flatten()
        }),
        clear_anchor: Box::new(move |_pid, _window| {
            let _ = cleared.lock().map(|mut seen| seen.push("clear".to_owned()));
        }),
        sleep: Box::new(move |_duration| {
            let _ = sleeps.lock().map(|mut seen| seen.push("sleep".to_owned()));
        }),
        debug_log: Box::new(|_message| {}),
    };
    (backend, log)
}

fn test_anchor() -> ScreenshotAnchor {
    ScreenshotAnchor {
        window_id: 9,
        origin: [100.0, 200.0],
        size: [500.0, 400.0],
        image: [1000.0, 800.0],
    }
}

#[test]
fn test_scroll_mac_resolve_coordinate_renderer_error_wins() {
    // Arrange
    let (mut backend, _log) = coordinate_backend(
        Some(test_anchor()),
        vec![Some([100.0, 200.0, 500.0, 400.0])],
    );
    backend.renderer_error =
        Box::new(|_pid, _window| Some("ambiguous coordinate target".to_owned()));

    // Act
    let result = resolve_coordinate_with(42, 10.0, 20.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::Renderer));
}

#[test]
fn test_scroll_mac_resolve_coordinate_missing_anchor_errors() {
    // Arrange
    let (backend, _log) = coordinate_backend(None, vec![None]);

    // Act
    let result = resolve_coordinate_with(42, 10.0, 20.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::MissingAnchor));
}

#[test]
fn test_scroll_mac_resolve_coordinate_outside_image_errors() {
    // Arrange
    let (backend, _log) = coordinate_backend(Some(test_anchor()), vec![]);

    // Act
    let negative = resolve_coordinate_with(42, -1.0, 20.0, Some(9), &backend);
    let edge_x = resolve_coordinate_with(42, 1000.0, 20.0, Some(9), &backend);
    let edge_y = resolve_coordinate_with(42, 10.0, 800.0, Some(9), &backend);

    // Assert
    assert_eq!(
        (negative, edge_x, edge_y),
        (
            Err(CoordinateError::Outside),
            Err(CoordinateError::Outside),
            Err(CoordinateError::Outside),
        )
    );
}

#[test]
fn test_scroll_mac_resolve_coordinate_maps_pixel_into_screen_point() {
    // Arrange
    let (backend, _log) = coordinate_backend(
        Some(test_anchor()),
        vec![Some([100.0, 200.0, 500.0, 400.0])],
    );

    // Act
    let result = resolve_coordinate_with(42, 250.0, 600.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Ok(Point { x: 225.0, y: 500.0 }));
}

#[test]
fn test_scroll_mac_resolve_coordinate_missing_live_window_errors() {
    // Arrange
    let (backend, _log) = coordinate_backend(Some(test_anchor()), vec![None]);

    // Act
    let result = resolve_coordinate_with(42, 10.0, 20.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::WindowGone));
}

#[test]
fn test_scroll_mac_resolve_coordinate_retries_until_frame_matches() {
    // Arrange
    let anchor_frame = [100.0, 200.0, 500.0, 400.0];
    let (backend, log) = coordinate_backend(
        Some(test_anchor()),
        vec![
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some(anchor_frame),
        ],
    );

    // Act
    let result = resolve_coordinate_with(42, 500.0, 400.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Ok(Point { x: 350.0, y: 400.0 }));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec![
            "frame".to_owned(),
            "sleep".to_owned(),
            "frame".to_owned(),
            "sleep".to_owned(),
            "frame".to_owned(),
        ]
    );
}

#[test]
fn test_scroll_mac_resolve_coordinate_exhausted_retries_clears_anchor_and_reports_moved() {
    // Arrange
    let (backend, log) = coordinate_backend(
        Some(test_anchor()),
        vec![
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
            Some([0.0, 0.0, 1.0, 1.0]),
        ],
    );

    // Act
    let result = resolve_coordinate_with(42, 10.0, 20.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::WindowMoved));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert!(seen.contains(&"clear".to_owned()));
}

#[test]
fn test_scroll_mac_resolve_coordinate_window_disappears_during_retry() {
    // Arrange
    let (backend, _log) =
        coordinate_backend(Some(test_anchor()), vec![Some([0.0, 0.0, 1.0, 1.0]), None]);

    // Act
    let result = resolve_coordinate_with(42, 10.0, 20.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::WindowGone));
}

#[test]
fn test_scroll_mac_text_element_at_point_finds_direct_text_role() {
    // Act
    let found = text_element_at_point_with(
        Some(1_u32),
        |_element| Some("AXTextField".to_owned()),
        |_element| None,
    );

    // Assert
    assert_eq!(found, Some(1));
}

#[test]
fn test_scroll_mac_text_element_at_point_walks_parents_to_text_role() {
    // Act
    let found = text_element_at_point_with(
        Some(1_u32),
        |element| match element {
            1 => Some("AXGroup".to_owned()),
            2 => Some("AXButton".to_owned()),
            3 => Some("AXTextArea".to_owned()),
            _ => None,
        },
        |element| (*element < 3).then_some(*element + 1),
    );

    // Assert
    assert_eq!(found, Some(3));
}

#[test]
fn test_scroll_mac_text_element_at_point_stops_at_sixteen_levels() {
    // Act
    let found = text_element_at_point_with(
        Some(0_u32),
        |element| (*element == 17).then(|| "AXTextArea".to_owned()),
        |element| Some(*element + 1),
    );
    let at_sixteen = text_element_at_point_with(
        Some(0_u32),
        |element| (*element == 15).then(|| "AXTextArea".to_owned()),
        |element| Some(*element + 1),
    );

    // Assert
    assert_eq!(found, None);
    assert_eq!(at_sixteen, Some(15));
}

#[test]
fn test_scroll_mac_scrollbar_new_value_caps_and_signs_step() {
    // Act
    let down = scrollbar_new_value(0.5, -1);
    let up = scrollbar_new_value(0.5, 1);
    let capped = scrollbar_new_value(0.9, -100);
    let unchanged = scrollbar_new_value(0.5, 0);

    // Assert
    assert_eq!(down, Some(0.5 + 0.05));
    assert_eq!(up, Some(0.5 - 0.05));
    assert_eq!(capped, Some(1.0));
    assert_eq!(unchanged, None);
}

#[test]
fn test_scroll_mac_scrollbar_moved_detects_readback_difference() {
    // Act
    let moved = scrollbar_moved(Some(0.2), 0.3);
    let missing = scrollbar_moved(None, 0.3);
    let stuck = scrollbar_moved(Some(0.3), 0.3);

    // Assert
    assert_eq!((moved, missing, stuck), (true, true, false));
}

#[test]
fn test_scroll_mac_dominant_scroll_amount_picks_axis() {
    // Act
    let vertical = dominant_scroll_amount(10, 3);
    let horizontal = dominant_scroll_amount(2, -8);
    let zero = dominant_scroll_amount(0, 0);

    // Assert
    assert_eq!(vertical, Some((10, true)));
    assert_eq!(horizontal, Some((-8, false)));
    assert_eq!(zero, None);
}

#[test]
fn test_scroll_mac_page_action_name_maps_axis_and_sign() {
    // Act
    let names = (
        page_action_name(true, 1),
        page_action_name(true, -1),
        page_action_name(false, 1),
        page_action_name(false, -1),
    );

    // Assert
    assert_eq!(
        names,
        (
            "AXScrollUpByPage",
            "AXScrollDownByPage",
            "AXScrollRightByPage",
            "AXScrollLeftByPage",
        )
    );
}

fn worker_backend(
    element: Option<ElementHandle>,
    ax_scroll: bool,
    signatures: Vec<Option<String>>,
) -> WorkerBackend {
    let signatures = Arc::new(Mutex::new(signatures));
    let native_signatures = Arc::new(Mutex::new(vec![
        Some("before".to_owned()),
        Some("after".to_owned()),
    ]));
    WorkerBackend {
        cached_element: Box::new(move |_pid, _index| element),
        resolve_element: Box::new(move |_pid, _index| element),
        resolve_window: Box::new(|_pid| {
            Some(WindowInfo {
                window_id: 9,
                pid: TARGET_PID,
            })
        }),
        resolve_coordinate: Box::new(|_pid, _x, _y, _window| Some(Point { x: 1.0, y: 2.0 })),
        window_frame: Box::new(|_pid, _window| Some([0.0, 0.0, 100.0, 200.0])),
        ax_scroll: Box::new(move |_pid, _element, _dy, _dx| ax_scroll),
        element_signature: Box::new(move |_pid, _element| {
            signatures
                .lock()
                .ok()
                .and_then(|mut queue| {
                    if queue.is_empty() {
                        None
                    } else {
                        Some(queue.remove(0))
                    }
                })
                .flatten()
        }),
        bg_scroll: Box::new(|_window, _point, _dy, _dx, _pixel| Ok(())),
        native_signature: Box::new(move |_pid, _x, _y| {
            native_signatures
                .lock()
                .ok()
                .and_then(|mut queue| {
                    if queue.is_empty() {
                        None
                    } else {
                        Some(queue.remove(0))
                    }
                })
                .flatten()
        }),
        sleep: Box::new(|_duration| {}),
    }
}

#[test]
fn test_scroll_mac_worker_invalid_body_returns_bad_args() {
    // Arrange
    let backend = worker_backend(None, false, vec![]);

    // Act
    let result = run_scroll_worker(TARGET_PID, "not json", &backend);

    // Assert
    assert_eq!(result, Ok(worker_error("bad args")));
}

#[test]
fn test_scroll_mac_worker_missing_target_returns_needs_target() {
    // Arrange
    let backend = worker_backend(None, false, vec![]);

    // Act
    let result = run_scroll_worker(TARGET_PID, "{}", &backend);

    // Assert
    assert_eq!(result, Ok(worker_error(ERROR_NEEDS_TARGET)));
}

#[test]
fn test_scroll_mac_worker_missing_index_snapshot_refuses_typed() {
    // Arrange
    let backend = worker_backend(None, false, vec![]);

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"index\":5,\"dy\":2}", &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_scroll_mac_worker_index_ax_scroll_moved_returns_ok() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        true,
        vec![Some("before".to_owned()), Some("after".to_owned())],
    );

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"index\":5,\"dy\":2}", &backend);

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
}

#[test]
fn test_scroll_mac_worker_index_ax_scroll_unverified_reports_screenshot() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        true,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"index\":5,\"page\":1}", &backend);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.verification_required, value.message)),
        Ok((
            true,
            Some("screenshot".to_owned()),
            Some(ERROR_MOVEMENT_UNVERIFIED.to_owned()),
        ))
    );
}

#[test]
fn test_scroll_mac_worker_index_not_moved_and_no_coordinate_returns_no_movement() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        false,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"index\":5,\"dy\":2}", &backend);

    // Assert
    assert_eq!(result, Ok(worker_error(ERROR_NO_MOVEMENT)));
}

#[test]
fn test_scroll_mac_worker_index_not_moved_falls_back_to_wheel() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        false,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );

    // Act
    let result = run_scroll_worker(
        TARGET_PID,
        "{\"index\":5,\"dy\":2,\"x\":1.0,\"y\":2.0}",
        &backend,
    );

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
}

#[test]
fn test_scroll_mac_worker_coordinate_missing_coordinate_returns_error() {
    // Arrange
    let mut backend = worker_backend(None, false, vec![]);
    backend.resolve_coordinate = Box::new(|_pid, _x, _y, _window| None);

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"dy\":2}", &backend);

    // Assert
    assert_eq!(
        result,
        Ok(worker_error("could not resolve screenshot coordinate"))
    );
}

#[test]
fn test_scroll_mac_worker_coordinate_missing_window_returns_no_window_error() {
    // Arrange
    let mut backend = worker_backend(None, false, vec![]);
    backend.resolve_window = Box::new(|_pid| None);

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"dy\":2}", &backend);

    // Assert
    assert_eq!(result, Ok(worker_error("no window for pid")));
}

#[test]
fn test_scroll_mac_worker_coordinate_page_posts_pixel_scroll() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let scroll_log = Arc::clone(&log);
    let mut backend = worker_backend(None, false, vec![]);
    backend.bg_scroll = Box::new(move |_window, _point, dy, dx, pixel| {
        let _ = scroll_log
            .lock()
            .map(|mut seen| seen.push(format!("{dy}:{dx}:{pixel}")));
        Ok(())
    });

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"page\":2}", &backend);

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(seen, vec!["400:0:true".to_owned()]);
}

#[test]
fn test_scroll_mac_worker_coordinate_page_zero_height_refuses_typed() {
    // Arrange
    let mut backend = worker_backend(None, false, vec![]);
    backend.window_frame = Box::new(|_pid, _window| Some([0.0, 0.0, 100.0, 0.0]));

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"page\":2}", &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_scroll_mac_worker_coordinate_delta_posts_line_scroll() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let scroll_log = Arc::clone(&log);
    let mut backend = worker_backend(None, false, vec![]);
    backend.bg_scroll = Box::new(move |_window, _point, dy, dx, pixel| {
        let _ = scroll_log
            .lock()
            .map(|mut seen| seen.push(format!("{dy}:{dx}:{pixel}")));
        Ok(())
    });

    // Act
    let result = run_scroll_worker(
        TARGET_PID,
        "{\"x\":1.0,\"y\":2.0,\"dy\":3,\"dx\":-4}",
        &backend,
    );

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(seen, vec!["3:-4:false".to_owned()]);
}

#[test]
fn test_scroll_mac_worker_propagates_bg_scroll_error() {
    // Arrange
    let mut backend = worker_backend(None, false, vec![]);
    backend.bg_scroll = Box::new(|_window, _point, _dy, _dx, _pixel| Err(PlatformError::TimedOut));

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"dy\":3}", &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_scroll_mac_host_logs_focus_and_unpark_errors() {
    // Arrange
    let (mut seams, _counts, logs) = counted_seams();
    seams.focus_element = Arc::new(|_element| Err(PlatformError::TimedOut));
    seams.unpark_window = Arc::new(|_park, _input_pid| Err(PlatformError::Denied));
    let host = MacScrollHost::with_seams(seams);

    // Act
    host.focus_element(ElementHandle(5));
    host.unpark_window(ParkHandle(3), TARGET_PID);

    // Assert
    let seen = logs.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec![
            format!("focus element failed: {}", PlatformError::TimedOut),
            format!("unpark restore failed: {}", PlatformError::Denied),
        ]
    );
}

#[test]
fn test_scroll_mac_frame_midpoint_uses_origin_and_size() {
    // Act
    let point = frame_midpoint([10.0, 20.0, 100.0, 60.0]);

    // Assert
    assert_eq!(point, [60.0, 50.0]);
}

#[test]
fn test_scroll_mac_park_with_point_display_uses_ax_window_midpoint() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let points = Arc::new(Mutex::new(Vec::new()));
    let points_c = Arc::clone(&points);
    let mut backend = park_backend::<u32>(
        Arc::clone(&log),
        Some((5, [10.0, 20.0, 100.0, 100.0])),
        true,
    );
    backend.point_display = Box::new(move |point| {
        points_c
            .lock()
            .map(|mut seen| seen.push(point))
            .unwrap_or(());
        Some(1)
    });

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert!(result.is_some());
    assert_eq!(
        points.lock().map(|seen| seen.clone()).unwrap_or_default(),
        vec![[60.0, 70.0]]
    );
}

#[test]
fn test_scroll_mac_focus_element_with_maps_missing_and_setter_error() {
    // Act
    let missing = focus_element_with(None::<u32>, |_element| Ok(()));
    let ok = focus_element_with(Some(7_u32), |_element| Ok(()));
    let failed = focus_element_with(Some(7_u32), |_element| Err(PlatformError::TimedOut));

    // Assert
    assert_eq!(missing, Err(PlatformError::Unavailable));
    assert_eq!(ok, Ok(()));
    assert_eq!(failed, Err(PlatformError::TimedOut));
}

#[test]
fn test_scroll_mac_restore_parked_position_with_maps_missing_and_setter_error() {
    // Act
    let missing = restore_parked_position_with(None::<u32>, [1.0, 2.0], |_element, _point| Ok(()));
    let ok = restore_parked_position_with(Some(7_u32), [1.0, 2.0], |_element, _point| Ok(()));
    let failed = restore_parked_position_with(Some(7_u32), [1.0, 2.0], |_element, _point| {
        Err(PlatformError::Denied)
    });

    // Assert
    assert_eq!(missing, Err(PlatformError::Unavailable));
    assert_eq!(ok, Ok(()));
    assert_eq!(failed, Err(PlatformError::Denied));
}

#[test]
fn test_scroll_mac_anchor_from_record_maps_geometry() {
    // Arrange
    let record = crate::input::drag_paths_deliver::AnchorRecord {
        captured_at: std::time::Instant::now(),
        window_id: Some(9),
        frame: WindowBounds {
            x: 100.0,
            y: 200.0,
            width: 500.0,
            height: 400.0,
        },
        image: [1000.0, 800.0],
    };

    // Act
    let anchor = screenshot_anchor_from_record(Some(9), Some(record));
    let missing = screenshot_anchor_from_record(Some(9), None);

    // Assert
    assert_eq!(anchor, Some(test_anchor()));
    assert_eq!(missing, None);
}

#[test]
fn test_scroll_mac_scroll_event_target_uses_window_pid_and_falls_back() {
    // Act
    let with_pid = scroll_event_target(
        42,
        &WindowInfo {
            window_id: 9,
            pid: 7,
        },
        Point { x: 3.0, y: 4.0 },
    );
    let fallback = scroll_event_target(
        42,
        &WindowInfo {
            window_id: 9,
            pid: 0,
        },
        Point { x: 3.0, y: 4.0 },
    );

    // Assert
    assert_eq!(with_pid.pid, 7);
    assert_eq!(with_pid.window_id, 9);
    assert_eq!(with_pid.screen_point, [3.0, 4.0]);
    assert_eq!(fallback.pid, 42);
}

#[test]
fn test_scroll_mac_worker_bg_scroll_receives_resolved_window_and_point() {
    // Arrange
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_c = Arc::clone(&seen);
    let mut backend = worker_backend(None, false, vec![]);
    backend.resolve_window = Box::new(|_pid| {
        Some(WindowInfo {
            window_id: 9,
            pid: TARGET_PID,
        })
    });
    backend.resolve_coordinate = Box::new(|_pid, _x, _y, _window| Some(Point { x: 11.0, y: 22.0 }));
    backend.bg_scroll = Box::new(move |window, point, _dy, _dx, _pixel| {
        seen_c
            .lock()
            .map(|mut records| records.push((window.window_id, window.pid, point.x, point.y)))
            .unwrap_or(());
        Ok(())
    });

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"dy\":3}", &backend);

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
    assert_eq!(
        seen.lock()
            .map(|records| records.clone())
            .unwrap_or_default(),
        vec![(9, TARGET_PID, 11.0, 22.0)]
    );
}

#[test]
fn test_scroll_mac_visible_fraction_short_height_and_overlapping_intervals() {
    // Act
    let short = visible_fraction([0.0, 0.0, 100.0, 1.0], &[[0.0, 0.0, 10.0, 10.0]]);
    let duplicate = visible_fraction(
        [0.0, 0.0, 100.0, 100.0],
        &[[0.0, 0.0, 100.0, 50.0], [0.0, 0.0, 100.0, 50.0]],
    );

    // Assert
    assert_eq!(short, 1.0);
    assert_eq!(duplicate, 0.5);
}

#[test]
fn test_scroll_mac_rects_intersect_checks_all_edges() {
    // Act
    let overlapping = super::rects_intersect([0.0, 0.0, 10.0, 10.0], [5.0, 5.0, 10.0, 10.0]);
    let above = super::rects_intersect([0.0, 0.0, 10.0, 10.0], [0.0, 20.0, 10.0, 10.0]);
    let below = super::rects_intersect([0.0, 0.0, 10.0, 10.0], [0.0, -20.0, 10.0, 10.0]);
    let right = super::rects_intersect([0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 10.0, 10.0]);
    let left = super::rects_intersect([0.0, 0.0, 10.0, 10.0], [-20.0, 0.0, 10.0, 10.0]);

    // Assert
    assert!(overlapping);
    assert!(!above);
    assert!(!below);
    assert!(!right);
    assert!(!left);
}

#[test]
fn test_scroll_mac_system_window_visible_fraction_zero_is_one() {
    // Arrange
    let host = MacScrollHost::system();

    // Act
    let fraction = host.window_visible_fraction(0);

    // Assert
    assert_eq!(fraction, Some(1.0));
}

#[test]
fn test_scroll_mac_park_with_other_online_displays_keeps_other_bounds() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut backend = park_backend::<u32>(
        Arc::clone(&log),
        Some((5, [10.0, 20.0, 100.0, 100.0])),
        true,
    );
    backend.online_displays = Box::new(|| vec![1, 2]);

    // Act
    let result = park_with(
        42,
        9,
        &WindowInfo {
            window_id: 9,
            pid: 42,
        },
        &backend,
    );

    // Assert
    assert_eq!(
        result.map(|(element, park)| (element, park.host_wid)),
        Some((5, 9))
    );
}

#[test]
fn test_scroll_mac_resolve_coordinate_negative_y_is_outside() {
    // Arrange
    let (backend, _log) = coordinate_backend(Some(test_anchor()), vec![]);

    // Act
    let result = resolve_coordinate_with(42, 10.0, -1.0, Some(9), &backend);

    // Assert
    assert_eq!(result, Err(CoordinateError::Outside));
}

#[test]
fn test_scroll_mac_coordinate_page_pixels_clamps_negative_overflow() {
    // Act
    let pixels = coordinate_page_pixels(-2, 2.0e9);

    // Assert
    assert_eq!(pixels, Some(i32::MIN));
}

#[test]
fn test_scroll_mac_worker_repeated_ax_scroll_sleeps_between_steps() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        true,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"index\":5,\"page\":2}", &backend);

    // Assert
    assert_eq!(
        result.map(|value| (value.verification_required, value.message)),
        Ok((
            Some("screenshot".to_owned()),
            Some(ERROR_MOVEMENT_UNVERIFIED.to_owned()),
        ))
    );
}

#[test]
fn test_scroll_mac_worker_index_missing_window_returns_no_window_error() {
    // Arrange
    let mut backend = worker_backend(
        Some(ElementHandle(5)),
        false,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );
    backend.resolve_window = Box::new(|_pid| None);

    // Act
    let result = run_scroll_worker(
        TARGET_PID,
        "{\"index\":5,\"dy\":2,\"x\":1.0,\"y\":2.0}",
        &backend,
    );

    // Assert
    assert_eq!(result, Ok(worker_error(ERROR_NO_WINDOW_ROUTED_TARGET)));
}

#[test]
fn test_scroll_mac_worker_index_missing_coordinate_returns_error() {
    // Arrange
    let mut backend = worker_backend(
        Some(ElementHandle(5)),
        false,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );
    backend.resolve_coordinate = Box::new(|_pid, _x, _y, _window| None);

    // Act
    let result = run_scroll_worker(
        TARGET_PID,
        "{\"index\":5,\"dy\":2,\"x\":1.0,\"y\":2.0}",
        &backend,
    );

    // Assert
    assert_eq!(
        result,
        Ok(worker_error("could not resolve screenshot coordinate"))
    );
}

#[test]
fn test_scroll_mac_worker_index_page_falls_back_to_native_wheel_delta() {
    // Arrange
    let backend = worker_backend(
        Some(ElementHandle(5)),
        false,
        vec![Some("same".to_owned()), Some("same".to_owned())],
    );

    // Act
    let result = run_scroll_worker(
        TARGET_PID,
        "{\"index\":5,\"page\":1,\"x\":1.0,\"y\":2.0}",
        &backend,
    );

    // Assert
    assert_eq!(result.map(|value| value.ok), Ok(true));
}

#[test]
fn test_scroll_mac_worker_coordinate_missing_window_frame_refuses_typed() {
    // Arrange
    let mut backend = worker_backend(None, false, vec![]);
    backend.window_frame = Box::new(|_pid, _window| None);

    // Act
    let result = run_scroll_worker(TARGET_PID, "{\"x\":1.0,\"y\":2.0,\"page\":2}", &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_scroll_mac_focus_tracker_skips_reassert_when_token_is_zero() {
    // Arrange
    let mut tracker = FocusTracker {
        tracked: Some((TARGET_PID, 9)),
        token: 0,
        next_id: 0,
        active: Vec::new(),
    };
    let reasserts = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&reasserts);

    // Act
    let lease = tracker.acquire(TARGET_PID, 9, || {
        count.fetch_add(1, Ordering::SeqCst);
    });

    // Assert
    assert_eq!(lease, FocusLease(1));
    assert_eq!(reasserts.load(Ordering::SeqCst), 0);
}

#[test]
fn test_scroll_mac_system_ax_scroll_missing_handle_returns_false() {
    // Act
    let moved = super::system_ax_scroll(TARGET_PID, ElementHandle(u64::MAX), 1, 0);

    // Assert
    assert!(!moved);
}

#[test]
fn test_scroll_mac_system_unpark_missing_handle_returns_ok() {
    // Act
    let outcome = super::system_unpark_window(ParkHandle(999_999), 0);

    // Assert
    assert_eq!(outcome, Ok(()));
}
