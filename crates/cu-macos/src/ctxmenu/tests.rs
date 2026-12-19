// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the annotated-session listen-only tap, its filter and the
//! macOS context-menu host seams (RE4 RT46).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::context_menu::{
    ContextMenuHost, ContextMenuRecovery, CursorPoint, ProcessIdentity, TapSource,
};

use crate::ffi::RawCgWindowInfo;

use super::{
    ContextMenuSeams, MacContextMenuTap, SystemClock, SystemContextMenuHost, TAP_EVENT_TYPE,
    TAP_EVENTS_OF_INTEREST, TAP_FIELD_PID, TAP_FIELD_SESSION, TAP_FIELD_WINDOW, TAP_LOCATION,
    TAP_OPTION_LISTEN_ONLY, TAP_PLACEMENT, TAP_SESSION_MAGIC, TapError, TapEvent, TapRequest,
    accepted_window, accepts_tap_event, process_identity_from, system_recovery, window_order_from,
};

const TARGET_PID: i32 = 42;
const WINDOW_ID: u32 = 7;

fn tap_event() -> TapEvent {
    TapEvent {
        event_type: TAP_EVENT_TYPE,
        field_40: TAP_SESSION_MAGIC,
        field_49: i64::from(TARGET_PID),
        field_47: i64::from(WINDOW_ID),
    }
}

fn raw_window(number: Option<i64>, layer: Option<i64>) -> RawCgWindowInfo {
    RawCgWindowInfo {
        window_number: number,
        owner_pid: Some(i64::from(TARGET_PID)),
        layer,
        bounds: None,
        title: None,
    }
}

fn counted_seams() -> (ContextMenuSeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..9).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let spi = next.next().unwrap_or_default();
    let running = next.next().unwrap_or_default();
    let front = next.next().unwrap_or_default();
    let focused = next.next().unwrap_or_default();
    let cursor = next.next().unwrap_or_default();
    let buttons = next.next().unwrap_or_default();
    let owner = next.next().unwrap_or_default();
    let order = next.next().unwrap_or_default();
    let clicks = next.next().unwrap_or_default();
    let seams = ContextMenuSeams {
        spi_available: Arc::new(move || {
            spi.fetch_add(1, Ordering::SeqCst);
            true
        }),
        running_identity: Arc::new(move |pid| {
            running.fetch_add(1, Ordering::SeqCst);
            (pid == TARGET_PID).then_some(ProcessIdentity {
                pid,
                launch_date: 100,
            })
        }),
        frontmost_identity: Arc::new(move || {
            front.fetch_add(1, Ordering::SeqCst);
            Some(ProcessIdentity {
                pid: 99,
                launch_date: 200,
            })
        }),
        focused_window_id: Arc::new(move |_pid| {
            focused.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW_ID)
        }),
        cursor_position: Arc::new(move || {
            cursor.fetch_add(1, Ordering::SeqCst);
            Some(CursorPoint { x: 1.0, y: 2.0 })
        }),
        any_mouse_button_down: Arc::new(move || {
            buttons.fetch_add(1, Ordering::SeqCst);
            false
        }),
        window_owner: Arc::new(move |_window_id| {
            owner.fetch_add(1, Ordering::SeqCst);
            Some(TARGET_PID)
        }),
        on_screen_order: Arc::new(move || {
            order.fetch_add(1, Ordering::SeqCst);
            vec![WINDOW_ID, 8]
        }),
        click_counters: Arc::new(move || {
            clicks.fetch_add(1, Ordering::SeqCst);
            [1, 2, 3]
        }),
    };
    (seams, counts)
}

#[test]
fn test_ctxmenu_tap_constants_match_contract() {
    // Act / Assert
    assert_eq!(TAP_LOCATION, 2);
    assert_eq!(TAP_PLACEMENT, 0);
    assert_eq!(TAP_OPTION_LISTEN_ONLY, 1);
    assert_eq!(TAP_EVENTS_OF_INTEREST, 1 << 21);
    assert_eq!(TAP_EVENTS_OF_INTEREST, 0x20_0000);
    assert_eq!(TAP_EVENT_TYPE, 0x15);
    assert_eq!(TAP_FIELD_SESSION, 0x40);
    assert_eq!(TAP_SESSION_MAGIC, 0xf102);
    assert_eq!(TAP_FIELD_WINDOW, 0x47);
    assert_eq!(TAP_FIELD_PID, 0x49);
    assert_eq!(
        TapRequest::annotated_session_listen_only(),
        TapRequest {
            location: 2,
            placement: 0,
            options: 1,
            events_of_interest: 0x20_0000,
        }
    );
}

#[test]
fn test_ctxmenu_tap_filter_accepts_only_exact_annotated_session_fields() {
    // Arrange
    let exact = tap_event();

    // Act / Assert
    assert!(accepts_tap_event(exact, TARGET_PID));
    assert!(!accepts_tap_event(
        TapEvent {
            event_type: 0x14,
            ..exact
        },
        TARGET_PID
    ));
    assert!(!accepts_tap_event(
        TapEvent {
            field_40: 0xf103,
            ..exact
        },
        TARGET_PID
    ));
    assert!(!accepts_tap_event(
        TapEvent {
            field_49: i64::from(TARGET_PID) + 1,
            ..exact
        },
        TARGET_PID
    ));
    assert!(!accepts_tap_event(
        TapEvent {
            field_47: 0,
            ..exact
        },
        TARGET_PID
    ));
    assert_eq!(accepted_window(exact, TARGET_PID), Some(WINDOW_ID));
    assert_eq!(
        accepted_window(
            TapEvent {
                event_type: 0x14,
                ..exact
            },
            TARGET_PID
        ),
        None
    );
    assert_eq!(
        accepted_window(
            TapEvent {
                field_47: i64::from(u32::MAX) + 1,
                ..exact
            },
            TARGET_PID
        ),
        None
    );
}

#[test]
fn test_ctxmenu_tap_error_maps_to_typed_tool_failure() {
    // Arrange
    let error = TapError::Unavailable;

    // Act
    let message = error.to_string();
    let failure = ToolFailure::from(error);

    // Assert
    assert_eq!(message, "menu-recovery tap unavailable");
    assert_eq!(
        failure,
        ToolFailure::preflight("menu-recovery tap unavailable")
    );
}

#[test]
fn test_ctxmenu_tap_install_passes_exact_request_and_tracks_token() {
    // Arrange
    let creator_calls = Arc::new(AtomicUsize::new(0));
    let captured = Arc::new(Mutex::new(None));
    let creator_calls_seam = Arc::clone(&creator_calls);
    let captured_seam = Arc::clone(&captured);
    let tap = MacContextMenuTap::with_creator(move |pid, request, sink| {
        creator_calls_seam.fetch_add(1, Ordering::SeqCst);
        *captured_seam.lock().unwrap_or_else(PoisonError::into_inner) = Some((pid, *request));
        sink(Some(WINDOW_ID));
        sink(None);
        Ok(Box::new(()))
    });

    // Act
    let first = tap.install(TARGET_PID);
    let second = tap.install(TARGET_PID);
    let token = tap.pending_token();
    let accepted = tap.accepted_token();

    // Assert
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
    assert_eq!(token, Some(WINDOW_ID));
    assert_eq!(accepted, Some(WINDOW_ID));
    assert_eq!(creator_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        *captured.lock().unwrap_or_else(PoisonError::into_inner),
        Some((TARGET_PID, TapRequest::annotated_session_listen_only()))
    );
}

#[test]
fn test_ctxmenu_tap_uninstall_drops_the_handle_idempotently() {
    // Arrange
    let tap = MacContextMenuTap::with_creator(|_pid, _request, _sink| Ok(Box::new(())));
    assert_eq!(tap.install(TARGET_PID), Ok(()));

    // Act
    tap.uninstall();
    tap.uninstall();

    // Assert
    assert_eq!(tap.pending_token(), None);
    let debug = format!("{tap:?}");
    assert!(debug.contains("MacContextMenuTap"));
}

#[test]
fn test_ctxmenu_tap_install_maps_creator_failure() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let seam = Arc::clone(&calls);
    let tap = MacContextMenuTap::with_creator(move |_pid, _request, _sink| {
        seam.fetch_add(1, Ordering::SeqCst);
        Err(TapError::Unavailable)
    });

    // Act
    let result = tap.install(TARGET_PID);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight("menu-recovery tap unavailable"))
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_ctxmenu_process_identity_from_rejects_terminated_and_missing_date() {
    // Act
    let terminated = process_identity_from(TARGET_PID, true, Some(1.5));
    let missing = process_identity_from(TARGET_PID, false, None);
    let present = process_identity_from(TARGET_PID, false, Some(1.5));

    // Assert
    assert_eq!(terminated, None);
    assert_eq!(missing, None);
    assert_eq!(
        present,
        Some(ProcessIdentity {
            pid: TARGET_PID,
            launch_date: 1.5_f64.to_bits(),
        })
    );
}

#[test]
fn test_ctxmenu_window_order_from_keeps_layer_zero_windows() {
    // Arrange
    let windows = [
        raw_window(Some(9), Some(0)),
        raw_window(Some(10), Some(1)),
        raw_window(None, Some(0)),
        raw_window(Some(-1), Some(0)),
        raw_window(Some(7), Some(0)),
    ];

    // Act
    let order = window_order_from(&windows);

    // Assert
    assert_eq!(order, vec![9, 7]);
}

#[test]
fn test_ctxmenu_system_host_delegates_every_method_to_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = SystemContextMenuHost::with_seams(seams);

    // Act
    let spi = host.spi_available();
    let running = host.running_identity(TARGET_PID);
    let front = host.frontmost_identity();
    let focused = host.focused_window_id(99);
    let cursor = host.cursor_position();
    let buttons = host.any_mouse_button_down();
    let owner = host.window_owner(WINDOW_ID);
    let order = host.on_screen_order();
    let clicks = host.click_counters();

    // Assert
    assert!(spi);
    assert_eq!(
        running,
        Some(ProcessIdentity {
            pid: TARGET_PID,
            launch_date: 100,
        })
    );
    assert_eq!(
        front,
        Some(ProcessIdentity {
            pid: 99,
            launch_date: 200,
        })
    );
    assert_eq!(focused, Some(WINDOW_ID));
    assert_eq!(cursor, Some(CursorPoint { x: 1.0, y: 2.0 }));
    assert!(!buttons);
    assert_eq!(owner, Some(TARGET_PID));
    assert_eq!(order, vec![WINDOW_ID, 8]);
    assert_eq!(clicks, [1, 2, 3]);
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 9]);
}

#[test]
fn test_ctxmenu_system_recovery_stops_without_arming() {
    // Arrange
    let recovery = system_recovery();

    // Act
    let stopped = recovery.stop();

    // Assert
    assert_eq!(stopped, Ok(()));
    let host_debug = format!("{:?}", SystemContextMenuHost::system());
    assert!(host_debug.contains("SystemContextMenuHost"));
}

#[test]
fn test_ctxmenu_system_clock_is_monotonic() {
    // Arrange
    let clock = SystemClock;

    // Act
    let first = clock.now();
    let second = clock.now();

    // Assert
    assert!(second >= first);
    assert!(first >= Duration::ZERO);
}

fn poison<T: Send>(mutex: &Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex.lock().unwrap_or_else(PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_ctxmenu_tap_recovers_after_poisoned_pending_lock() {
    // Arrange
    let tap = MacContextMenuTap::with_creator(|_pid, _request, sink| {
        sink(Some(WINDOW_ID));
        Ok(Box::new(()))
    });
    poison(tap.pending.as_ref());

    // Act
    let installed = tap.install(TARGET_PID);
    let token = tap.pending_token();

    // Assert
    assert_eq!(installed, Ok(()));
    assert_eq!(token, Some(WINDOW_ID));
}

#[test]
fn test_ctxmenu_tap_recovers_after_poisoned_handle_lock() {
    // Arrange
    let tap = MacContextMenuTap::with_creator(|_pid, _request, _sink| Ok(Box::new(())));
    poison(&tap.handle);

    // Act
    let first = tap.install(TARGET_PID);
    tap.uninstall();
    let second = tap.install(TARGET_PID);

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
}
