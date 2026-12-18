// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `select_text` host seams (RE4 RT42).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cu_core::input::select_text::{
    CachedNodeLookup, ElementHandle, SelectTextHost, SelectTextSelection,
};
use cu_core::platform::PlatformError;
use cu_core::tools::select_text::Selection;

use super::{MacSelectTextHost, SelectTextSeams};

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
