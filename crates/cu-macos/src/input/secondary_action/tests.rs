// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `perform_secondary_action` host seams (RE4 RT42).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::secondary_action::{ElementHandle, SecondaryActionHost, TargetLookup};
use cu_core::platform::PlatformError;

use super::{MacSecondaryActionHost, SecondaryActionSeams};

const TARGET_PID: i32 = 42;
const ELEMENT: ElementHandle = ElementHandle(9);

type Counters = Vec<Arc<AtomicUsize>>;

fn counted_seams() -> (SecondaryActionSeams, Counters) {
    let counts: Vec<Arc<AtomicUsize>> = (0..10).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let lookup = next.next().unwrap_or_default();
    let record = next.next().unwrap_or_default();
    let release = next.next().unwrap_or_default();
    let blocked = next.next().unwrap_or_default();
    let window = next.next().unwrap_or_default();
    let invalidate = next.next().unwrap_or_default();
    let perform = next.next().unwrap_or_default();
    let semantic = next.next().unwrap_or_default();
    let observe = next.next().unwrap_or_default();
    let sleep = next.next().unwrap_or_default();
    let seams = SecondaryActionSeams {
        lookup_target: Arc::new(move |_pid, _index| {
            lookup.fetch_add(1, Ordering::SeqCst);
            TargetLookup::MissingSnapshot
        }),
        record_action: Arc::new(move |_pid, _index, _kind| {
            record.fetch_add(1, Ordering::SeqCst);
        }),
        release_context_menu: Arc::new(move |_pid| {
            release.fetch_add(1, Ordering::SeqCst);
        }),
        native_sheet_blocked: Arc::new(move |_pid, _index, _element| {
            blocked.fetch_add(1, Ordering::SeqCst);
            Some(false)
        }),
        host_window_id: Arc::new(move |_pid, _element| {
            window.fetch_add(1, Ordering::SeqCst);
            Some(7)
        }),
        burst_invalidate: Arc::new(move |_pid| {
            invalidate.fetch_add(1, Ordering::SeqCst);
        }),
        perform_action: Arc::new(move |_pid, _element, _action| {
            perform.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        perform_semantic_menu_action: Arc::new(move |_pid, _index, _action, _window_id| {
            semantic.fetch_add(1, Ordering::SeqCst);
            let mut result = cu_core::input::verify::unverifiable();
            result.message = Some("semantic".to_owned());
            result
        }),
        observe_open_menu: Arc::new(move |_pid| {
            observe.fetch_add(1, Ordering::SeqCst);
            Some(true)
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
    };
    (seams, counts)
}

#[test]
fn test_secondary_action_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacSecondaryActionHost::with_seams(seams);

    // Act
    let lookup = host.lookup_target(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 9);
    host.release_context_menu(TARGET_PID);
    let blocked = host.native_sheet_blocked(TARGET_PID, 1, ELEMENT);
    let window = host.host_window_id(TARGET_PID, ELEMENT);
    host.burst_invalidate(TARGET_PID);
    let performed = host.perform_action(TARGET_PID, ELEMENT, "AXShowMenu");
    let semantic = host.perform_semantic_menu_action(TARGET_PID, 1, "AXShowMenu", Some(7));
    let observed = host.observe_open_menu(TARGET_PID);
    host.sleep(Duration::from_millis(80));

    // Assert
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
    assert_eq!(blocked, Some(false));
    assert_eq!(window, Some(7));
    assert_eq!(performed, Ok(()));
    assert_eq!(semantic.message.as_deref(), Some("semantic"));
    assert_eq!(observed, Some(true));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 10]);
}

#[test]
fn test_secondary_action_mac_system_seams_degrade_typed() {
    // Arrange
    let host = MacSecondaryActionHost::system();

    // Act
    let lookup = host.lookup_target(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 9);
    host.release_context_menu(TARGET_PID);
    let blocked = host.native_sheet_blocked(TARGET_PID, 1, ELEMENT);
    let window = host.host_window_id(TARGET_PID, ELEMENT);
    host.burst_invalidate(TARGET_PID);
    let performed = host.perform_action(TARGET_PID, ELEMENT, "AXShowMenu");
    let semantic = host.perform_semantic_menu_action(TARGET_PID, 1, "AXShowMenu", Some(7));
    let observed = host.observe_open_menu(TARGET_PID);
    host.sleep(Duration::ZERO);

    // Assert
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
    assert_eq!(blocked, None);
    assert_eq!(window, None);
    assert_eq!(performed, Err(PlatformError::Unavailable));
    assert!(!semantic.ok);
    assert_eq!(
        semantic.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(observed, None);
    assert!(format!("{host:?}").contains("MacSecondaryActionHost"));
}
