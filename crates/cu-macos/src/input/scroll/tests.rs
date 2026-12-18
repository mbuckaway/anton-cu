// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `scroll` host seams (RE4 RT40).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::input::scroll::{
    ERROR_NEEDS_TARGET, ElementHandle, FocusLease, ParkHandle, Point, ScrollHost, WindowInfo,
    worker_error,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::PlatformError;

use super::{MacScrollHost, ScrollSeams, window_info_from_windows};
use crate::ffi::RawAxWindow;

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
    host.release_focus_lease(FocusLease(0));
    host.unpark_window(ParkHandle(0), pid);
    let no_target = host.scroll_worker(pid, "{}");
    let invalid = host.scroll_worker(pid, "not json");
    let indexed = host.scroll_worker(pid, "{\"index\":5}");

    // Assert
    assert_eq!(fraction, None);
    assert_eq!(park, None);
    assert_eq!(cached, None);
    assert_eq!(coordinate, None);
    assert_eq!(hit, None);
    assert_eq!(lease, None);
    assert_eq!(no_target, Ok(worker_error(ERROR_NEEDS_TARGET)));
    assert_eq!(invalid, Err(PlatformError::Unavailable));
    assert_eq!(indexed, Err(PlatformError::Unavailable));
}
