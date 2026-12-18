// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `paste` host and clipboard transaction (RE4 RT43).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use cu_core::input::paste::{
    Activation, ERROR_EMPTY_PASTE, ElementHandle, PasteHost, PasteTarget, PendingPasteOperation,
    PreparedPaste, TextRange, WindowInfo, unobserved_delivery,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

use super::{
    ClipboardState, MacPasteHost, PasteDeliverySeams, PasteSeams, deliver_prepared_paste,
    system_post_paste,
};

const TARGET_PID: i32 = 42;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(7);

const TARGET: PasteTarget = PasteTarget {
    pid: TARGET_PID,
    window_id: WINDOW_ID,
};
const WINDOW: WindowInfo = WindowInfo {
    window_id: WINDOW_ID,
    pid: TARGET_PID,
};
const ACTIVATION: Activation = Activation {
    pid: TARGET_PID,
    window_id: WINDOW_ID,
};
const RANGE: TextRange = TextRange {
    location: 1,
    length: 2,
};

fn prepared(text: &str, format: &str) -> PreparedPaste {
    PreparedPaste {
        format: format.to_owned(),
        text: text.to_owned(),
        element: Some(ELEMENT),
    }
}

fn operation() -> PendingPasteOperation {
    PendingPasteOperation {
        format: "text".to_owned(),
        text: "hello".to_owned(),
    }
}

fn snapshot<T: Clone>(mutex: &Mutex<Vec<T>>) -> Vec<T> {
    mutex.lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn marker() -> OkResult {
    let mut result = unverifiable();
    result.message = Some("delivered".to_owned());
    result
}

fn counted_seams() -> (PasteSeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..20).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let explicit = next.next().unwrap_or_default();
    let keyboard = next.next().unwrap_or_default();
    let preferred = next.next().unwrap_or_default();
    let resolve = next.next().unwrap_or_default();
    let guard = next.next().unwrap_or_default();
    let focused = next.next().unwrap_or_default();
    let native = next.next().unwrap_or_default();
    let bound = next.next().unwrap_or_default();
    let preserve = next.next().unwrap_or_default();
    let host_window = next.next().unwrap_or_default();
    let string = next.next().unwrap_or_default();
    let range = next.next().unwrap_or_default();
    let equal = next.next().unwrap_or_default();
    let ancestor = next.next().unwrap_or_default();
    let complete = next.next().unwrap_or_default();
    let begin = next.next().unwrap_or_default();
    let end = next.next().unwrap_or_default();
    let terminated = next.next().unwrap_or_default();
    let frontmost = next.next().unwrap_or_default();
    let run = next.next().unwrap_or_default();
    let seams = PasteSeams {
        explicit_action_window: Arc::new(move |_pid, _window_id| {
            explicit.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW)
        }),
        explicit_keyboard_window: Arc::new(move |_pid| {
            keyboard.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW)
        }),
        preferred_window_from_list: Arc::new(move |_pid| {
            preferred.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW)
        }),
        resolve_window: Arc::new(move |_pid| {
            resolve.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW)
        }),
        pending_editor_write_guard: Arc::new(move |_target, _operation| {
            guard.fetch_add(1, Ordering::SeqCst);
            Some(marker())
        }),
        focused_text_element: Arc::new(move |_pid| {
            focused.fetch_add(1, Ordering::SeqCst);
            Some(ELEMENT)
        }),
        focused_native_text_element: Arc::new(move |_target| {
            native.fetch_add(1, Ordering::SeqCst);
            Some(ELEMENT)
        }),
        preparation_is_bound: Arc::new(move |_target| {
            bound.fetch_add(1, Ordering::SeqCst);
            true
        }),
        preserve_inactive_text_focus: Arc::new(move |_target| {
            preserve.fetch_add(1, Ordering::SeqCst);
            None
        }),
        host_window_id: Arc::new(move |_element| {
            host_window.fetch_add(1, Ordering::SeqCst);
            Some(WINDOW_ID)
        }),
        string_value: Arc::new(move |_element| {
            string.fetch_add(1, Ordering::SeqCst);
            Some("value".to_owned())
        }),
        selected_text_range: Arc::new(move |_element| {
            range.fetch_add(1, Ordering::SeqCst);
            Some(RANGE)
        }),
        element_equal: Arc::new(move |_first, _second| {
            equal.fetch_add(1, Ordering::SeqCst);
            true
        }),
        web_area_ancestor: Arc::new(move |_element, _max_depth| {
            ancestor.fetch_add(1, Ordering::SeqCst);
            true
        }),
        complete_renderer_preparation: Arc::new(move |_target| {
            complete.fetch_add(1, Ordering::SeqCst);
        }),
        begin_activation: Arc::new(move |_activation| {
            begin.fetch_add(1, Ordering::SeqCst);
            true
        }),
        end_activation: Arc::new(move |_activation, _activated| {
            end.fetch_add(1, Ordering::SeqCst);
        }),
        app_terminated: Arc::new(move |_pid| {
            terminated.fetch_add(1, Ordering::SeqCst);
            false
        }),
        frontmost_pid: Arc::new(move || {
            frontmost.fetch_add(1, Ordering::SeqCst);
            Some(TARGET_PID)
        }),
        run_prepared_paste: Arc::new(move |_target, _prepared| {
            run.fetch_add(1, Ordering::SeqCst);
            marker()
        }),
    };
    (seams, counts)
}

#[test]
fn test_paste_deliver_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacPasteHost::with_seams(seams);

    // Act
    let explicit = host.explicit_action_window(TARGET_PID, WINDOW_ID);
    let keyboard = host.explicit_keyboard_window(TARGET_PID);
    let preferred = host.preferred_window_from_list(TARGET_PID);
    let resolved = host.resolve_window(TARGET_PID);
    let guard = host.pending_editor_write_guard(&TARGET, &operation());
    let focused = host.focused_text_element(TARGET_PID);
    let native = host.focused_native_text_element(&TARGET);
    let bound = host.preparation_is_bound(&TARGET);
    let preserved = host.preserve_inactive_text_focus(&TARGET);
    let host_window = host.host_window_id(ELEMENT);
    let string = host.string_value(ELEMENT);
    let range = host.selected_text_range(ELEMENT);
    let equal = host.element_equal(ELEMENT, ELEMENT);
    let ancestor = host.web_area_ancestor(ELEMENT, 64);
    host.complete_renderer_preparation(&TARGET);
    let activated = host.begin_activation(&ACTIVATION);
    host.end_activation(&ACTIVATION, activated);
    let terminated = host.app_terminated(TARGET_PID);
    let frontmost = host.frontmost_pid();
    let delivered = host.run_prepared_paste(&TARGET, &prepared("hello", "text"));

    // Assert
    assert_eq!(explicit, Some(WINDOW));
    assert_eq!(keyboard, Some(WINDOW));
    assert_eq!(preferred, Some(WINDOW));
    assert_eq!(resolved, Some(WINDOW));
    assert_eq!(guard, Some(marker()));
    assert_eq!(focused, Some(ELEMENT));
    assert_eq!(native, Some(ELEMENT));
    assert!(bound);
    assert_eq!(preserved, None);
    assert_eq!(host_window, Some(WINDOW_ID));
    assert_eq!(string, Some("value".to_owned()));
    assert_eq!(range, Some(RANGE));
    assert!(equal);
    assert!(ancestor);
    assert!(activated);
    assert!(!terminated);
    assert_eq!(frontmost, Some(TARGET_PID));
    assert_eq!(delivered, marker());
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 20]);
}

#[test]
fn test_paste_deliver_mac_system_seams_degrade_typed() {
    // Arrange
    let host = MacPasteHost::system();

    // Act
    let explicit = host.explicit_action_window(TARGET_PID, WINDOW_ID);
    let keyboard = host.explicit_keyboard_window(TARGET_PID);
    let preferred = host.preferred_window_from_list(TARGET_PID);
    let resolved = host.resolve_window(TARGET_PID);
    let guard = host.pending_editor_write_guard(&TARGET, &operation());
    let focused = host.focused_text_element(TARGET_PID);
    let native = host.focused_native_text_element(&TARGET);
    let bound = host.preparation_is_bound(&TARGET);
    let preserved = host.preserve_inactive_text_focus(&TARGET);
    let host_window = host.host_window_id(ELEMENT);
    let string = host.string_value(ELEMENT);
    let range = host.selected_text_range(ELEMENT);
    let equal = host.element_equal(ELEMENT, ELEMENT);
    let ancestor = host.web_area_ancestor(ELEMENT, 64);
    host.complete_renderer_preparation(&TARGET);
    let activated = host.begin_activation(&ACTIVATION);
    host.end_activation(&ACTIVATION, activated);
    let terminated = host.app_terminated(TARGET_PID);
    let frontmost = host.frontmost_pid();
    let delivered = host.run_prepared_paste(&TARGET, &prepared("hello", "text"));
    let empty = host.run_prepared_paste(&TARGET, &prepared("", "text"));

    // Assert
    assert_eq!(explicit, None);
    assert_eq!(keyboard, None);
    assert_eq!(preferred, None);
    assert_eq!(resolved, None);
    assert_eq!(
        guard.and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
    assert_eq!(focused, None);
    assert_eq!(native, None);
    assert!(!bound);
    assert_eq!(preserved, None);
    assert_eq!(host_window, None);
    assert_eq!(string, None);
    assert_eq!(range, None);
    assert!(!equal);
    assert!(!ancestor);
    assert!(!activated);
    assert!(terminated);
    assert_eq!(frontmost, None);
    assert_eq!(
        delivered.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(empty.error.as_deref(), Some(ERROR_EMPTY_PASTE));
    assert!(format!("{host:?}").contains("MacPasteHost"));
}

fn quiet_delivery() -> PasteDeliverySeams {
    PasteDeliverySeams {
        save_clipboard: Arc::new(|| Some(ClipboardState { text: None })),
        write_clipboard: Arc::new(|_text, _format| Ok(())),
        restore_clipboard: Arc::new(|_state| {}),
        post_paste: Arc::new(|_pid, _window_id| Ok(())),
    }
}

#[test]
fn test_paste_deliver_empty_text_refuses_without_clipboard_or_post() {
    // Arrange
    let saves = Arc::new(AtomicUsize::new(0));
    let writes = Arc::new(AtomicUsize::new(0));
    let saves_c = Arc::clone(&saves);
    let writes_c = Arc::clone(&writes);
    let seams = PasteDeliverySeams {
        save_clipboard: Arc::new(move || {
            saves_c.fetch_add(1, Ordering::SeqCst);
            Some(ClipboardState { text: None })
        }),
        write_clipboard: Arc::new(move |_text, _format| {
            writes_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        restore_clipboard: Arc::new(|_state| {}),
        post_paste: Arc::new(|_pid, _window_id| Ok(())),
    };

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_EMPTY_PASTE));
    assert_eq!(saves.load(Ordering::SeqCst), 0);
    assert_eq!(writes.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_success_saves_writes_posts_and_retains_clipboard() {
    // Arrange
    let saved = ClipboardState {
        text: Some("old".to_owned()),
    };
    let writes = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let posts = Arc::new(Mutex::new(Vec::<(i32, u32)>::new()));
    let saved_c = saved.clone();
    let writes_c = Arc::clone(&writes);
    let restores_c = Arc::clone(&restores);
    let posts_c = Arc::clone(&posts);
    let seams = PasteDeliverySeams {
        save_clipboard: Arc::new(move || Some(saved_c.clone())),
        write_clipboard: Arc::new(move |text, format| {
            writes_c
                .lock()
                .map(|mut guard| guard.push((text.to_owned(), format.to_owned())))
                .map_err(|_| PlatformError::Unavailable)?;
            Ok(())
        }),
        restore_clipboard: Arc::new(move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
        }),
        post_paste: Arc::new(move |pid, window_id| {
            posts_c
                .lock()
                .map(|mut guard| guard.push((pid, window_id)))
                .map_err(|_| PlatformError::Unavailable)?;
            Ok(())
        }),
    };

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "md"), &seams);

    // Assert
    assert_eq!(result, unobserved_delivery(WINDOW_ID));
    assert_eq!(
        snapshot(&writes),
        vec![("hello".to_owned(), "md".to_owned())]
    );
    assert_eq!(snapshot(&posts), vec![(TARGET_PID, WINDOW_ID)]);
    assert!(snapshot(&restores).is_empty());
}

#[test]
fn test_paste_deliver_write_failure_restores_clipboard_and_skips_post() {
    // Arrange
    let saved = ClipboardState {
        text: Some("old".to_owned()),
    };
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let posted = Arc::new(AtomicUsize::new(0));
    let saved_c = saved.clone();
    let restores_c = Arc::clone(&restores);
    let posted_c = Arc::clone(&posted);
    let seams = PasteDeliverySeams {
        save_clipboard: Arc::new(move || Some(saved_c.clone())),
        write_clipboard: Arc::new(|_text, _format| Err(PlatformError::Denied)),
        restore_clipboard: Arc::new(move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
        }),
        post_paste: Arc::new(move |_pid, _window_id| {
            posted_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(snapshot(&restores), vec![saved]);
    assert_eq!(posted.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_post_failure_restores_clipboard_and_returns_error() {
    // Arrange
    let saved = ClipboardState {
        text: Some("old".to_owned()),
    };
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let saved_c = saved.clone();
    let restores_c = Arc::clone(&restores);
    let seams = PasteDeliverySeams {
        save_clipboard: Arc::new(move || Some(saved_c.clone())),
        write_clipboard: Arc::new(|_text, _format| Ok(())),
        restore_clipboard: Arc::new(move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
        }),
        post_paste: Arc::new(|_pid, _window_id| Err(PlatformError::TimedOut)),
    };

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "html"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
    assert_eq!(snapshot(&restores), vec![saved]);
}

#[test]
fn test_paste_deliver_save_unavailable_returns_unavailable() {
    // Arrange
    let writes = Arc::new(AtomicUsize::new(0));
    let writes_c = Arc::clone(&writes);
    let seams = PasteDeliverySeams {
        save_clipboard: Arc::new(|| None),
        write_clipboard: Arc::new(move |_text, _format| {
            writes_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        restore_clipboard: Arc::new(|_state| {}),
        post_paste: Arc::new(|_pid, _window_id| Ok(())),
    };

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(writes.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_system_post_paste_rejects_non_positive_pid() {
    // Arrange / Act
    let zero = system_post_paste(0, WINDOW_ID);
    let negative = system_post_paste(-1, WINDOW_ID);

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
}

#[test]
fn test_paste_deliver_system_post_paste_degrades_for_valid_pid() {
    // Arrange / Act
    let result = system_post_paste(TARGET_PID, WINDOW_ID);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_paste_deliver_quiet_seams_accept_a_normal_request() {
    // Arrange
    let seams = quiet_delivery();

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert_eq!(result, unobserved_delivery(WINDOW_ID));
}
