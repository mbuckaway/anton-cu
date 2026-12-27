// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `paste` host and clipboard transaction (RE4 RT43).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::input::Cancellation;
use cu_core::input::paste::{
    Activation, ERROR_EMPTY_PASTE, ERROR_FOCUS_PREP_UNBOUND, ElementHandle, FORMAT_HTML, FORMAT_MD,
    FORMAT_TEXT, MAX_WEB_AREA_DEPTH, PasteControl, PasteHost, PasteRequest, PasteTarget,
    PendingPasteOperation, PreparedPaste, TextRange, WindowInfo, paste, unobserved_delivery,
};
use cu_core::input::pending_writes::{LaunchDate, Operation, PendingEditorWrites, Scope};
use cu_core::input::verify::unverifiable;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

use crate::input::post::EventSpec;

use super::{
    ActivationIdentity, ClipboardState, CollectedStates, ERROR_NO_LIVE_RENDERER_FOCUS,
    ERROR_PREPARED_EDITOR_MISSING, EditorState, FocusRead, K_AX_ERROR_NO_VALUE, MacPasteHost,
    NativeFocusBackend, PASTE_KEY_FLAGS_CMD, PASTE_KEYCODE_V, PasteDeliverySeams, PasteSeams,
    PendingClipboardRestoration, PreserveRequest, PreserveSeams, ShutdownSummary,
    classify_focused_read, deliver_prepared_paste, focused_native_text_element_with,
    initial_preserve_window, paste_key_specs, paste_pending_operation, pending_paste_guard,
    post_paste_with, restore_clipboard_state_with, restore_pending_clipboard_with,
    system_post_paste, with_preserved_inactive_text_focus, write_clipboard_for_format,
};

const TARGET_PID: i32 = 42;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(7);
const AX_WINDOW: u64 = 101;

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

fn saved_state(text: Option<&str>, generation: i64) -> ClipboardState {
    ClipboardState {
        text: text.map(str::to_owned),
        generation,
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

fn delivery_seams(
    save: impl Fn() -> Option<ClipboardState> + Send + Sync + 'static,
    write: impl Fn(&str, &str) -> Result<(), PlatformError> + Send + Sync + 'static,
    restore: impl Fn(&ClipboardState) -> Result<(), PlatformError> + Send + Sync + 'static,
    post: impl Fn(i32, u32) -> Result<(), PlatformError> + Send + Sync + 'static,
) -> PasteDeliverySeams {
    PasteDeliverySeams {
        save_clipboard: Arc::new(save),
        write_clipboard: Arc::new(write),
        restore_clipboard: Arc::new(restore),
        post_paste: Arc::new(post),
        clipboard_generation: Arc::new(|| Some(1)),
        register_pending_restore: Arc::new(|_saved, _generation| {}),
    }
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
fn test_paste_deliver_mac_system_seams_use_live_contract() {
    // Arrange
    let host = MacPasteHost::system();

    // Act
    let explicit = host.explicit_action_window(TARGET_PID, WINDOW_ID);
    let zero_pid = host.explicit_action_window(0, WINDOW_ID);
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
    let equal = host.element_equal(ELEMENT, ElementHandle(8));
    let ancestor = host.web_area_ancestor(ELEMENT, 64);
    host.complete_renderer_preparation(&TARGET);
    let activated = host.begin_activation(&ACTIVATION);
    host.end_activation(&ACTIVATION, activated);
    let terminated = host.app_terminated(TARGET_PID);
    let empty = host.run_prepared_paste(&TARGET, &prepared("", "text"));

    // Assert
    assert_eq!(explicit, None);
    assert_eq!(zero_pid, None);
    assert_eq!(keyboard, None);
    assert_eq!(preferred, None);
    assert_eq!(resolved, None);
    assert_eq!(guard, None);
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
    assert_eq!(empty.error.as_deref(), Some(ERROR_EMPTY_PASTE));
    assert!(format!("{host:?}").contains("MacPasteHost"));
}

#[test]
fn test_paste_deliver_empty_text_refuses_without_clipboard_or_post() {
    // Arrange
    let saves = Arc::new(AtomicUsize::new(0));
    let writes = Arc::new(AtomicUsize::new(0));
    let saves_c = Arc::clone(&saves);
    let writes_c = Arc::clone(&writes);
    let seams = delivery_seams(
        move || {
            saves_c.fetch_add(1, Ordering::SeqCst);
            Some(saved_state(None, 0))
        },
        move |_text, _format| {
            writes_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_state| Ok(()),
        |_pid, _window_id| Ok(()),
    );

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
    let saved = saved_state(Some("old"), 3);
    let writes = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let posts = Arc::new(Mutex::new(Vec::<(i32, u32)>::new()));
    let registered = Arc::new(Mutex::new(Vec::<(ClipboardState, Option<i64>)>::new()));
    let writes_c = Arc::clone(&writes);
    let restores_c = Arc::clone(&restores);
    let posts_c = Arc::clone(&posts);
    let registered_c = Arc::clone(&registered);
    let saved_c = saved.clone();
    let mut seams = delivery_seams(
        move || Some(saved_c.clone()),
        move |text, format| {
            writes_c
                .lock()
                .map(|mut guard| guard.push((text.to_owned(), format.to_owned())))
                .map_err(|_| PlatformError::Unavailable)?;
            Ok(())
        },
        move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
            Ok(())
        },
        move |pid, window_id| {
            posts_c
                .lock()
                .map(|mut guard| guard.push((pid, window_id)))
                .map_err(|_| PlatformError::Unavailable)?;
            Ok(())
        },
    );
    seams.clipboard_generation = Arc::new(|| Some(4));
    seams.register_pending_restore = Arc::new(move |state, generation| {
        registered_c
            .lock()
            .map(|mut guard| guard.push((state.clone(), generation)))
            .unwrap_or(());
    });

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
    assert_eq!(snapshot(&registered), vec![(saved, Some(4))]);
}

#[test]
fn test_paste_deliver_write_failure_restores_clipboard_and_skips_post() {
    // Arrange
    let saved = saved_state(Some("old"), 3);
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let posted = Arc::new(AtomicUsize::new(0));
    let restores_c = Arc::clone(&restores);
    let posted_c = Arc::clone(&posted);
    let saved_c = saved.clone();
    let seams = delivery_seams(
        move || Some(saved_c.clone()),
        |_text, _format| Err(PlatformError::Denied),
        move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
            Ok(())
        },
        move |_pid, _window_id| {
            posted_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    );

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(snapshot(&restores), vec![saved]);
    assert_eq!(posted.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_post_failure_restores_clipboard_when_generation_unchanged() {
    // Arrange
    let saved = saved_state(Some("old"), 3);
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restores_c = Arc::clone(&restores);
    let saved_c = saved.clone();
    let seams = delivery_seams(
        move || Some(saved_c.clone()),
        |_text, _format| Ok(()),
        move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
            Ok(())
        },
        |_pid, _window_id| Err(PlatformError::TimedOut),
    );

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "html"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
    assert_eq!(snapshot(&restores), vec![saved]);
}

#[test]
fn test_paste_deliver_post_failure_skips_restore_when_generation_changed() {
    // Arrange
    let restores = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restores_c = Arc::clone(&restores);
    let generations = Arc::new(Mutex::new(VecDeque::from([Some(4), Some(5)])));
    let generations_c = Arc::clone(&generations);
    let mut seams = delivery_seams(
        || Some(saved_state(Some("old"), 3)),
        |_text, _format| Ok(()),
        move |state| {
            restores_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
            Ok(())
        },
        |_pid, _window_id| Err(PlatformError::TimedOut),
    );
    seams.clipboard_generation = Arc::new(move || {
        generations_c
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front())
            .unwrap_or(None)
    });

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
    assert_eq!(snapshot(&restores), Vec::new());
}

#[test]
fn test_paste_deliver_save_unavailable_returns_unavailable() {
    // Arrange
    let writes = Arc::new(AtomicUsize::new(0));
    let writes_c = Arc::clone(&writes);
    let seams = delivery_seams(
        || None,
        move |_text, _format| {
            writes_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_state| Ok(()),
        |_pid, _window_id| Ok(()),
    );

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
    // Act
    let zero = system_post_paste(0, WINDOW_ID);
    let negative = system_post_paste(-1, WINDOW_ID);

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
}

#[test]
fn test_paste_deliver_quiet_seams_accept_a_normal_request() {
    // Arrange
    let seams = delivery_seams(
        || Some(saved_state(None, 0)),
        |_text, _format| Ok(()),
        |_state| Ok(()),
        |_pid, _window_id| Ok(()),
    );

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert_eq!(result, unobserved_delivery(WINDOW_ID));
}

#[test]
fn test_paste_deliver_pending_registry_restores_unchanged_and_skips_changed() {
    // Arrange
    let mut registry = PendingClipboardRestoration::new();
    let unchanged = saved_state(Some("first"), 3);
    let changed = saved_state(Some("second"), 4);
    registry.register(unchanged.clone(), Some(5));
    registry.register(changed, Some(6));
    let restored = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restored_c = Arc::clone(&restored);

    // Act
    let summary = registry.restore_all_if_unchanged(Some(5), |state| {
        restored_c
            .lock()
            .map(|mut guard| guard.push(state.clone()))
            .unwrap_or(());
    });
    let second = registry.restore_all_if_unchanged(Some(5), |_state| {});

    // Assert
    assert_eq!(
        summary,
        ShutdownSummary {
            restored: 1,
            skipped_changed: 1,
        }
    );
    assert_eq!(snapshot(&restored), vec![unchanged]);
    assert_eq!(second, ShutdownSummary::default());
}

#[test]
fn test_paste_deliver_shutdown_restore_with_restores_unchanged_and_skips_changed() {
    // Arrange
    let mut registry = PendingClipboardRestoration::new();
    let unchanged = saved_state(Some("first"), 3);
    let changed = saved_state(Some("second"), 4);
    registry.register(unchanged.clone(), Some(5));
    registry.register(changed, Some(6));
    let restored = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restored_c = Arc::clone(&restored);

    // Act
    let summary = restore_pending_clipboard_with(
        &mut registry,
        || Some(5),
        |state| {
            restored_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
        },
    );

    // Assert
    assert_eq!(
        summary,
        ShutdownSummary {
            restored: 1,
            skipped_changed: 1,
        }
    );
    assert_eq!(snapshot(&restored), vec![unchanged]);
}

#[test]
fn test_paste_deliver_shutdown_restore_with_none_generation_matches_none_expectation() {
    // Arrange
    let mut registry = PendingClipboardRestoration::new();
    let unchanged = saved_state(None, 0);
    registry.register(unchanged.clone(), None);
    registry.register(saved_state(Some("other"), 1), Some(0));
    let restored = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restored_c = Arc::clone(&restored);

    // Act
    let summary = restore_pending_clipboard_with(
        &mut registry,
        || None,
        |state| {
            restored_c
                .lock()
                .map(|mut guard| guard.push(state.clone()))
                .unwrap_or(());
        },
    );

    // Assert
    assert_eq!(
        summary,
        ShutdownSummary {
            restored: 1,
            skipped_changed: 1,
        }
    );
    assert_eq!(snapshot(&restored), vec![unchanged]);
}

#[test]
fn test_paste_deliver_shutdown_restore_with_empty_registry_returns_default() {
    // Arrange
    let mut registry = PendingClipboardRestoration::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);

    // Act
    let summary = restore_pending_clipboard_with(
        &mut registry,
        || Some(1),
        |_state| {
            calls_c.fetch_add(1, Ordering::SeqCst);
        },
    );

    // Assert
    assert_eq!(summary, ShutdownSummary::default());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_paste_key_specs_match_fixture_contract() {
    // Act
    let specs = paste_key_specs();

    // Assert
    assert_eq!(PASTE_KEYCODE_V, 9);
    assert_eq!(PASTE_KEY_FLAGS_CMD, 0x0010_0000);
    assert_eq!(
        specs,
        [
            EventSpec::Key {
                code: 9,
                key_down: true,
                flags: 0x0010_0000,
            },
            EventSpec::Key {
                code: 9,
                key_down: false,
                flags: 0x0010_0000,
            },
        ]
    );
}

#[test]
fn test_paste_deliver_post_paste_with_posts_cmd_v_down_then_up() {
    // Arrange
    let posted = Arc::new(Mutex::new(Vec::<(i32, EventSpec)>::new()));
    let posted_c = Arc::clone(&posted);

    // Act
    let result = post_paste_with(TARGET_PID, move |pid, spec| {
        posted_c
            .lock()
            .map(|mut guard| guard.push((pid, *spec)))
            .unwrap_or(());
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        snapshot(&posted),
        vec![
            (TARGET_PID, paste_key_specs()[0]),
            (TARGET_PID, paste_key_specs()[1]),
        ]
    );
}

#[test]
fn test_paste_deliver_post_paste_with_maps_error_and_stops() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);

    // Act
    let result = post_paste_with(TARGET_PID, move |_pid, _spec| {
        calls_c.fetch_add(1, Ordering::SeqCst);
        Err(crate::input::post::PostError::EventCreationFailed)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_paste_deliver_post_paste_with_rejects_non_positive_pid() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);

    // Act
    let zero = post_paste_with(0, move |_pid, _spec| {
        calls_c.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let negative = post_paste_with(-1, |_pid, _spec| Ok(()));

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_write_clipboard_format_accepts_text_and_refuses_others() {
    // Arrange
    let writes = Arc::new(Mutex::new(Vec::<String>::new()));
    let writes_c = Arc::clone(&writes);
    let text_result = write_clipboard_for_format(FORMAT_TEXT, "hello", move |text| {
        writes_c
            .lock()
            .map(|mut guard| guard.push(text.to_owned()))
            .unwrap_or(());
        Ok(7)
    });
    let unsupported_calls = Arc::new(AtomicUsize::new(0));
    let unsupported_c = Arc::clone(&unsupported_calls);
    let markdown = write_clipboard_for_format("md", "hello", move |_text| {
        unsupported_c.fetch_add(1, Ordering::SeqCst);
        Ok(7)
    });
    let html = write_clipboard_for_format("html", "hello", |_text| Ok(7));

    // Assert
    assert_eq!(text_result, Ok(()));
    assert_eq!(snapshot(&writes), vec!["hello".to_owned()]);
    assert_eq!(markdown, Err(PlatformError::Unavailable));
    assert_eq!(html, Err(PlatformError::Unavailable));
    assert_eq!(unsupported_calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_restore_clipboard_state_writes_text_or_clears() {
    // Arrange
    let wrote = Arc::new(Mutex::new(Vec::<String>::new()));
    let wrote_c = Arc::clone(&wrote);
    let cleared = Arc::new(AtomicUsize::new(0));
    let cleared_c = Arc::clone(&cleared);

    // Act
    let with_text = restore_clipboard_state_with(
        &saved_state(Some("old"), 1),
        move |text| {
            wrote_c
                .lock()
                .map(|mut guard| guard.push(text.to_owned()))
                .unwrap_or(());
            Ok(())
        },
        || Ok(()),
    );
    let without_text = restore_clipboard_state_with(
        &saved_state(None, 1),
        |_text| Ok(()),
        move || {
            cleared_c.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    );

    // Assert
    assert_eq!(with_text, Ok(()));
    assert_eq!(snapshot(&wrote), vec!["old".to_owned()]);
    assert_eq!(without_text, Ok(()));
    assert_eq!(cleared.load(Ordering::SeqCst), 1);
}

#[test]
fn test_paste_deliver_classify_focused_read_maps_statuses() {
    // Act / Assert
    assert_eq!(classify_focused_read(-25212, None), FocusRead::NoValue);
    assert_eq!(classify_focused_read(-25212, Some(9)), FocusRead::NoValue);
    assert_eq!(classify_focused_read(0, Some(5)), FocusRead::Element(5));
    assert_eq!(classify_focused_read(0, None), FocusRead::Error(0));
    assert_eq!(
        classify_focused_read(-25201, Some(5)),
        FocusRead::Error(-25201)
    );
}

fn editor_state(element: u64, role: &str, value: &str, selection: u64) -> EditorState {
    EditorState {
        element,
        role: role.to_owned(),
        value: value.to_owned(),
        selection,
    }
}

fn preserve_request() -> PreserveRequest {
    PreserveRequest {
        pid: TARGET_PID,
        window_id: WINDOW_ID,
        has_bound_target: true,
        allow_pending_web_area: false,
        target: None,
    }
}

fn collect_then_none(calls: &Arc<AtomicUsize>, first: EditorState) -> CollectedStates {
    if calls.fetch_add(1, Ordering::SeqCst) == 0 {
        CollectedStates {
            states: Some(vec![first]),
            label: None,
            flag: false,
        }
    } else {
        CollectedStates {
            states: None,
            label: None,
            flag: false,
        }
    }
}

fn collect_first_then_second(
    calls: &Arc<AtomicUsize>,
    first: EditorState,
    second: EditorState,
) -> CollectedStates {
    if calls.fetch_add(1, Ordering::SeqCst) == 0 {
        CollectedStates {
            states: Some(vec![first]),
            label: None,
            flag: false,
        }
    } else {
        CollectedStates {
            states: Some(vec![second]),
            label: None,
            flag: false,
        }
    }
}

fn base_preserve_seams() -> PreserveSeams {
    let state = editor_state(1, "AXTextArea", "body", 4);
    PreserveSeams {
        read_focused_ui: Arc::new(|_pid| FocusRead::NoValue),
        role_of: Arc::new(|element| {
            Some(
                match element {
                    1 => "AXTextArea",
                    2 => "AXWebArea",
                    _ => "AXGroup",
                }
                .to_owned(),
            )
        }),
        host_window_id: Arc::new(|_element| Some(WINDOW_ID)),
        ax_window: Arc::new(|_pid, _window_id| Some(AX_WINDOW)),
        collect_states: Arc::new(move |_pid, _window| CollectedStates {
            states: Some(vec![state.clone()]),
            label: None,
            flag: false,
        }),
        element_equal: Arc::new(|left, right| left == right),
        frontmost_pid: Arc::new(|| Some(99)),
        cursor_point: Arc::new(|| Some((1.0, 2.0))),
        any_mouse_button_down: Arc::new(|| false),
        by_f: Arc::new(|_pid, _window_id| true),
        identity: Arc::new(|| ActivationIdentity {
            background_owner_id: Some(77),
            session_id: 5,
            request_id: 6,
        }),
        begin_activation: Arc::new(|_pid, _window_id, _focus, _request, _session| true),
        end_activation: Arc::new(|_pid, _window_id, _activated| {}),
        request_renderer_scope_release: Arc::new(|_pid| {}),
        complete_renderer_preparation: Arc::new(|_pid, _window_id| {}),
        focused_text_element: Arc::new(|_pid| Some(1)),
        wait_for_prepared_focus: Arc::new(|_pid, _window_id, _states| Some(1)),
    }
}

#[test]
fn test_paste_deliver_initial_preserve_window_accepts_no_value_and_returns_ax_window() {
    // Arrange
    let seams = base_preserve_seams();

    // Act
    let result = initial_preserve_window(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(AX_WINDOW)));
}

#[test]
fn test_paste_deliver_initial_preserve_window_declines_unaccepted_element() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.read_focused_ui = Arc::new(|_pid| FocusRead::Element(1));

    // Act
    let result = initial_preserve_window(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_initial_preserve_window_declines_other_ax_error() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.read_focused_ui = Arc::new(|_pid| FocusRead::Error(-25201));

    // Act
    let result = initial_preserve_window(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_initial_preserve_window_accepts_pending_web_area_focus() {
    // Arrange
    let mut request = preserve_request();
    request.allow_pending_web_area = true;
    let mut seams = base_preserve_seams();
    seams.read_focused_ui = Arc::new(|_pid| FocusRead::Element(2));

    // Act
    let result = initial_preserve_window(request, &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(AX_WINDOW)));
}

#[test]
fn test_paste_deliver_initial_preserve_window_rejects_web_area_with_other_role_or_window() {
    // Arrange
    let mut request = preserve_request();
    request.allow_pending_web_area = true;
    let mut wrong_role = base_preserve_seams();
    wrong_role.read_focused_ui = Arc::new(|_pid| FocusRead::Element(3));
    let mut wrong_window = base_preserve_seams();
    wrong_window.read_focused_ui = Arc::new(|_pid| FocusRead::Element(2));
    wrong_window.host_window_id = Arc::new(|_element| Some(99));

    // Act
    let role_result = initial_preserve_window(request, &wrong_role);
    let window_result = initial_preserve_window(request, &wrong_window);

    // Assert
    assert_eq!(role_result.map_err(|boxed| *boxed), Ok(None));
    assert_eq!(window_result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_initial_preserve_window_declines_missing_ax_window() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.ax_window = Arc::new(|_pid, _window_id| None);

    // Act
    let result = initial_preserve_window(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_with_preserved_focus_succeeds_with_focused_candidate() {
    // Arrange
    let seams = base_preserve_seams();
    let begins = Arc::new(Mutex::new(Vec::<(i32, u32, u64, u64, u64)>::new()));
    let begins_c = Arc::clone(&begins);
    let ends = Arc::new(Mutex::new(Vec::<(i32, u32, bool)>::new()));
    let ends_c = Arc::clone(&ends);
    let releases = Arc::new(AtomicUsize::new(0));
    let releases_c = Arc::clone(&releases);
    let completions = Arc::new(AtomicUsize::new(0));
    let completions_c = Arc::clone(&completions);
    let mut seams = seams;
    seams.begin_activation = Arc::new(move |pid, window_id, focus, request, session| {
        begins_c
            .lock()
            .map(|mut guard| guard.push((pid, window_id, focus, request, session)))
            .unwrap_or(());
        true
    });
    seams.end_activation = Arc::new(move |pid, window_id, activated| {
        ends_c
            .lock()
            .map(|mut guard| guard.push((pid, window_id, activated)))
            .unwrap_or(());
    });
    seams.request_renderer_scope_release = Arc::new(move |_pid| {
        releases_c.fetch_add(1, Ordering::SeqCst);
    });
    seams.complete_renderer_preparation = Arc::new(move |_pid, _window_id| {
        completions_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(1)));
    assert_eq!(snapshot(&begins), vec![(TARGET_PID, WINDOW_ID, 77, 6, 5)]);
    assert_eq!(snapshot(&ends), vec![(TARGET_PID, WINDOW_ID, true)]);
    assert_eq!(releases.load(Ordering::SeqCst), 1);
    assert_eq!(completions.load(Ordering::SeqCst), 1);
}

#[test]
fn test_paste_deliver_with_preserved_focus_uses_session_id_without_background_owner() {
    // Arrange
    let begins = Arc::new(Mutex::new(Vec::<(i32, u32, u64, u64, u64)>::new()));
    let begins_c = Arc::clone(&begins);
    let mut seams = base_preserve_seams();
    seams.identity = Arc::new(|| ActivationIdentity {
        background_owner_id: None,
        session_id: 5,
        request_id: 6,
    });
    seams.begin_activation = Arc::new(move |pid, window_id, focus, request, session| {
        begins_c
            .lock()
            .map(|mut guard| guard.push((pid, window_id, focus, request, session)))
            .unwrap_or(());
        true
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(1)));
    assert_eq!(snapshot(&begins), vec![(TARGET_PID, WINDOW_ID, 5, 6, 5)]);
}

#[test]
fn test_paste_deliver_with_preserved_focus_returns_requested_target() {
    // Arrange
    let mut request = preserve_request();
    request.target = Some(1);
    let seams = base_preserve_seams();

    // Act
    let result = with_preserved_inactive_text_focus(request, &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(1)));
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_missing_requested_target() {
    // Arrange
    let mut request = preserve_request();
    request.target = Some(2);
    let seams = base_preserve_seams();

    // Act
    let result = with_preserved_inactive_text_focus(request, &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_declines_missing_states_without_flag() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(|_pid, _window| CollectedStates {
        states: None,
        label: None,
        flag: false,
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_failed_collection_with_flag() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(|_pid, _window| CollectedStates {
        states: None,
        label: Some("unknown".to_owned()),
        flag: true,
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_declines_empty_states_without_flag() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(|_pid, _window| CollectedStates {
        states: Some(Vec::new()),
        label: None,
        flag: false,
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(None));
}

#[test]
fn test_paste_deliver_with_preserved_focus_requires_bound_target() {
    // Arrange
    let mut request = preserve_request();
    request.has_bound_target = false;
    let seams = base_preserve_seams();

    // Act
    let result = with_preserved_inactive_text_focus(request, &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

fn assert_preserve_precondition_failure(seams: &PreserveSeams) -> String {
    let result = with_preserved_inactive_text_focus(preserve_request(), seams);
    result
        .map_err(|boxed| *boxed)
        .err()
        .and_then(|result| result.error)
        .unwrap_or_default()
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_each_desktop_precondition() {
    // Arrange
    let mut missing_front = base_preserve_seams();
    missing_front.frontmost_pid = Arc::new(|| None);
    let mut same_pid = base_preserve_seams();
    same_pid.frontmost_pid = Arc::new(|| Some(TARGET_PID));
    let mut no_cursor = base_preserve_seams();
    no_cursor.cursor_point = Arc::new(|| None);
    let mut button_down = base_preserve_seams();
    button_down.any_mouse_button_down = Arc::new(|| true);
    let mut by_f_false = base_preserve_seams();
    by_f_false.by_f = Arc::new(|_pid, _window_id| false);

    // Act
    let results = vec![
        assert_preserve_precondition_failure(&missing_front),
        assert_preserve_precondition_failure(&same_pid),
        assert_preserve_precondition_failure(&no_cursor),
        assert_preserve_precondition_failure(&button_down),
        assert_preserve_precondition_failure(&by_f_false),
    ];

    // Assert
    assert_eq!(results, vec!["platform service unavailable".to_owned(); 5]);
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_begin_failure_and_ends_inactive() {
    // Arrange
    let ends = Arc::new(Mutex::new(Vec::<(i32, u32, bool)>::new()));
    let ends_c = Arc::clone(&ends);
    let releases = Arc::new(AtomicUsize::new(0));
    let releases_c = Arc::clone(&releases);
    let mut seams = base_preserve_seams();
    seams.begin_activation = Arc::new(|_pid, _window_id, _focus, _request, _session| false);
    seams.end_activation = Arc::new(move |pid, window_id, activated| {
        ends_c
            .lock()
            .map(|mut guard| guard.push((pid, window_id, activated)))
            .unwrap_or(());
    });
    seams.request_renderer_scope_release = Arc::new(move |_pid| {
        releases_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
    assert_eq!(snapshot(&ends), vec![(TARGET_PID, WINDOW_ID, false)]);
    assert_eq!(releases.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_second_by_f_false() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);
    let mut seams = base_preserve_seams();
    seams.by_f = Arc::new(move |_pid, _window_id| calls_c.fetch_add(1, Ordering::SeqCst) == 0);

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_second_collection_mismatch() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);
    let first = editor_state(1, "AXTextArea", "body", 4);
    let second = editor_state(1, "AXTextArea", "other", 4);
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(move |_pid, _window| CollectedStates {
        states: Some(vec![if calls_c.fetch_add(1, Ordering::SeqCst) == 0 {
            first.clone()
        } else {
            second.clone()
        }]),
        label: None,
        flag: false,
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_second_collection_none() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);
    let first = editor_state(1, "AXTextArea", "body", 4);
    let mut seams = base_preserve_seams();
    seams.collect_states =
        Arc::new(move |_pid, _window| collect_then_none(&calls_c, first.clone()));

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

fn preserve_result_with_second_state(second: EditorState) -> Result<Option<u64>, Box<OkResult>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_c = Arc::clone(&calls);
    let first = editor_state(1, "AXTextArea", "body", 4);
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(move |_pid, _window| CollectedStates {
        states: Some(vec![if calls_c.fetch_add(1, Ordering::SeqCst) == 0 {
            first.clone()
        } else {
            second.clone()
        }]),
        label: None,
        flag: false,
    });
    with_preserved_inactive_text_focus(preserve_request(), &seams)
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_each_state_entry_mismatch() {
    // Arrange
    let role = preserve_result_with_second_state(editor_state(1, "AXGroup", "body", 4));
    let value = preserve_result_with_second_state(editor_state(1, "AXTextArea", "other", 4));
    let selection = preserve_result_with_second_state(editor_state(1, "AXTextArea", "body", 9));
    let element = {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_c = Arc::clone(&calls);
        let first = editor_state(1, "AXTextArea", "body", 4);
        let second = editor_state(2, "AXTextArea", "body", 4);
        let mut seams = base_preserve_seams();
        seams.collect_states = Arc::new(move |_pid, _window| CollectedStates {
            states: Some(vec![if calls_c.fetch_add(1, Ordering::SeqCst) == 0 {
                first.clone()
            } else {
                second.clone()
            }]),
            label: None,
            flag: false,
        });
        with_preserved_inactive_text_focus(preserve_request(), &seams)
    };

    // Assert
    assert_eq!(
        role.map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
    assert_eq!(
        value
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
    assert_eq!(
        selection
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
    assert_eq!(
        element
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_missing_target_in_second_states() {
    // Arrange
    let mut request = preserve_request();
    request.target = Some(2);
    let equal_calls = Arc::new(AtomicUsize::new(0));
    let equal_calls_c = Arc::clone(&equal_calls);
    let collect_calls = Arc::new(AtomicUsize::new(0));
    let collect_calls_c = Arc::clone(&collect_calls);
    let mut seams = base_preserve_seams();
    seams.element_equal = Arc::new(move |left, right| {
        let first_check = equal_calls_c.fetch_add(1, Ordering::SeqCst) == 0;
        first_check || left == right || matches!((left, right), (1, 3) | (3, 1))
    });
    seams.collect_states = Arc::new(move |_pid, _window| {
        collect_first_then_second(
            &collect_calls_c,
            editor_state(1, "AXTextArea", "body", 4),
            editor_state(3, "AXTextArea", "body", 4),
        )
    });

    // Act
    let result = with_preserved_inactive_text_focus(request, &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some(ERROR_PREPARED_EDITOR_MISSING.to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_uses_wait_candidate_when_focus_missing() {
    // Arrange
    let waits = Arc::new(AtomicUsize::new(0));
    let waits_c = Arc::clone(&waits);
    let mut seams = base_preserve_seams();
    seams.focused_text_element = Arc::new(|_pid| None);
    seams.wait_for_prepared_focus = Arc::new(move |_pid, _window_id, _states| {
        waits_c.fetch_add(1, Ordering::SeqCst);
        Some(1)
    });

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(1)));
    assert_eq!(waits.load(Ordering::SeqCst), 1);
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_wait_failure() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.focused_text_element = Arc::new(|_pid| None);
    seams.wait_for_prepared_focus = Arc::new(|_pid, _window_id, _states| None);

    // Act
    let result = with_preserved_inactive_text_focus(preserve_request(), &seams);

    // Assert
    assert_eq!(
        result
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some("platform service unavailable".to_owned())
    );
}

#[test]
fn test_paste_deliver_with_preserved_focus_refuses_invalid_candidate_focus() {
    // Arrange
    let wrong_role = {
        let mut seams = base_preserve_seams();
        seams.role_of = Arc::new(|_element| Some("AXGroup".to_owned()));
        with_preserved_inactive_text_focus(preserve_request(), &seams)
    };
    let wrong_window = {
        let mut seams = base_preserve_seams();
        seams.host_window_id = Arc::new(|_element| Some(99));
        with_preserved_inactive_text_focus(preserve_request(), &seams)
    };
    let not_in_states = {
        let mut seams = base_preserve_seams();
        seams.focused_text_element = Arc::new(|_pid| Some(222));
        with_preserved_inactive_text_focus(preserve_request(), &seams)
    };

    // Assert
    assert_eq!(
        wrong_role
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some(ERROR_NO_LIVE_RENDERER_FOCUS.to_owned())
    );
    assert_eq!(
        wrong_window
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some(ERROR_NO_LIVE_RENDERER_FOCUS.to_owned())
    );
    assert_eq!(
        not_in_states
            .map_err(|boxed| *boxed)
            .err()
            .and_then(|result| result.error),
        Some(ERROR_NO_LIVE_RENDERER_FOCUS.to_owned())
    );
}

#[test]
fn test_paste_deliver_focused_native_target_returns_accepted_focus() {
    // Arrange
    let backend = NativeFocusBackend {
        focused_text_element: Box::new(|_pid| Some(5_u64)),
        attrs_valid: Box::new(|_element| true),
        host_window_id: Box::new(|_element| Some(WINDOW_ID)),
        is_native_text: Box::new(|_element, _window_id| true),
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    };

    // Act
    let result = focused_native_text_element_with(TARGET_PID, WINDOW_ID, &backend);

    // Assert
    assert_eq!(result, Some(5));
}

#[test]
fn test_paste_deliver_focused_native_target_rejects_focus_and_uses_single_child() {
    // Arrange
    let backend = NativeFocusBackend {
        focused_text_element: Box::new(|_pid| Some(5_u64)),
        attrs_valid: Box::new(|_element| false),
        host_window_id: Box::new(|_element| Some(WINDOW_ID)),
        is_native_text: Box::new(|_element, _window_id| true),
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    };

    // Act
    let result = focused_native_text_element_with(TARGET_PID, WINDOW_ID, &backend);

    // Assert
    assert_eq!(result, Some(10));
}

#[test]
fn test_paste_deliver_focused_native_target_rejects_focus_on_window_or_native_mismatch() {
    // Arrange
    let wrong_window = NativeFocusBackend {
        focused_text_element: Box::new(|_pid| Some(5_u64)),
        attrs_valid: Box::new(|_element| true),
        host_window_id: Box::new(|_element| Some(99)),
        is_native_text: Box::new(|_element, _window_id| true),
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    };
    let not_native = NativeFocusBackend {
        focused_text_element: Box::new(|_pid| Some(5_u64)),
        attrs_valid: Box::new(|_element| true),
        host_window_id: Box::new(|_element| Some(WINDOW_ID)),
        is_native_text: Box::new(|_element, _window_id| false),
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    };

    // Assert
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &wrong_window),
        Some(10)
    );
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &not_native),
        Some(10)
    );
}

#[test]
fn test_paste_deliver_focused_native_target_refuses_missing_window_or_sheets_or_traversal() {
    // Arrange
    let no_window = NativeFocusBackend {
        focused_text_element: Box::new(|_pid| None::<u64>),
        attrs_valid: Box::new(|_element| true),
        host_window_id: Box::new(|_element| Some(WINDOW_ID)),
        is_native_text: Box::new(|_element, _window_id| true),
        ax_window: Box::new(|_pid, _window_id| None::<u64>),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    };
    let sheets = NativeFocusBackend {
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| true),
        traverse: Box::new(|_window| (true, vec![10_u64])),
        ..no_window_base()
    };
    let not_done = NativeFocusBackend {
        traverse: Box::new(|_window| (false, vec![10_u64])),
        ..no_window_base()
    };
    let two = NativeFocusBackend {
        traverse: Box::new(|_window| (true, vec![10_u64, 11_u64])),
        ..no_window_base()
    };

    // Assert
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &no_window),
        None
    );
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &sheets),
        None
    );
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &not_done),
        None
    );
    assert_eq!(
        focused_native_text_element_with(TARGET_PID, WINDOW_ID, &two),
        None
    );
}

fn no_window_base() -> NativeFocusBackend<u64> {
    NativeFocusBackend {
        focused_text_element: Box::new(|_pid| None::<u64>),
        attrs_valid: Box::new(|_element| true),
        host_window_id: Box::new(|_element| Some(WINDOW_ID)),
        is_native_text: Box::new(|_element, _window_id| true),
        ax_window: Box::new(|_pid, _window_id| Some(9_u64)),
        sheets_non_empty: Box::new(|_window| false),
        traverse: Box::new(|_window| (true, vec![10_u64])),
    }
}

#[test]
fn test_paste_deliver_paste_pending_operation_is_edit_with_clear_false() {
    // Act
    let operation = paste_pending_operation(&operation());

    // Assert
    assert_eq!(
        operation,
        Operation::Edit {
            text: "hello".to_owned(),
            clear: false,
            format: "text".to_owned(),
        }
    );
}

#[test]
fn test_paste_deliver_pending_paste_guard_allows_empty_table() {
    // Arrange
    let mut pending = PendingEditorWrites::new();

    // Act
    let result = pending_paste_guard(&mut pending, &TARGET, &operation());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_paste_deliver_pending_paste_guard_blocks_recorded_pid() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let id = pending.record_unverified(
        Scope {
            pid: TARGET_PID,
            launch_date: LaunchDate::from_bits(1),
            window: Some("9".to_owned()),
        },
        Operation::Other,
    );

    // Act
    let result = pending_paste_guard(&mut pending, &TARGET, &operation());

    // Assert
    let blocked = result.unwrap_or_else(unverifiable);
    assert!(!blocked.ok);
    assert_eq!(
        blocked.error.as_deref(),
        Some(
            format!(
                "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
            )
            .as_str()
        )
    );
}

#[test]
fn test_paste_deliver_window_helpers_use_matching_window_and_none_when_missing() {
    // Arrange
    let windows = vec![
        crate::ffi::RawAxWindow {
            window_id: Some(4),
            subrole: None,
            title: None,
            position: None,
            size: None,
        },
        crate::ffi::RawAxWindow {
            window_id: Some(5),
            subrole: None,
            title: None,
            position: None,
            size: None,
        },
    ];

    // Act
    let explicit = super::explicit_window_from_windows(TARGET_PID, 5, &windows);
    let missing = super::explicit_window_from_windows(TARGET_PID, 9, &windows);
    let preferred = super::preferred_window_from_windows(TARGET_PID, &windows);
    let empty = super::preferred_window_from_windows(TARGET_PID, &[]);

    // Assert
    assert_eq!(
        explicit,
        Some(WindowInfo {
            window_id: 5,
            pid: TARGET_PID,
        })
    );
    assert_eq!(missing, None);
    assert_eq!(
        preferred,
        Some(WindowInfo {
            window_id: 4,
            pid: TARGET_PID,
        })
    );
    assert_eq!(empty, None);
}

#[test]
fn test_paste_deliver_activation_identity_focus_uuid_prefers_background_owner() {
    // Arrange
    let with_owner = ActivationIdentity {
        background_owner_id: Some(7),
        session_id: 5,
        request_id: 6,
    };
    let without_owner = ActivationIdentity {
        background_owner_id: None,
        session_id: 5,
        request_id: 6,
    };

    // Act / Assert
    assert_eq!(with_owner.focus_uuid(), 7);
    assert_eq!(without_owner.focus_uuid(), 5);
}

#[test]
fn test_paste_deliver_preserve_request_is_copy() {
    // Arrange
    let request = preserve_request();

    // Act
    let copy = request;

    // Assert
    assert_eq!(copy, request);
    assert_eq!(Duration::ZERO, Duration::ZERO);
}

#[test]
fn test_paste_deliver_traverse_single_text_candidate_collects_text_roles() {
    // Act
    let (done, found) = super::traverse_single_text_candidate(
        1_u64,
        4,
        |element| match *element {
            1 => Some("AXTextArea".to_owned()),
            2 => Some("AXGroup".to_owned()),
            3 => Some("AXTextField".to_owned()),
            _ => None,
        },
        |element| match *element {
            1 => vec![2_u64, 3_u64],
            _ => Vec::new(),
        },
    );

    // Assert
    assert!(done);
    assert_eq!(found.len(), 2);
    assert!(found.contains(&1));
    assert!(found.contains(&3));
}

#[test]
fn test_paste_deliver_traverse_single_text_candidate_marks_limit_exceeded() {
    // Act
    let (done, found) = super::traverse_single_text_candidate(
        1_u64,
        2,
        |element| (*element == 1).then_some("AXTextArea".to_owned()),
        |element| match *element {
            1 => vec![2_u64, 3_u64],
            _ => Vec::new(),
        },
    );

    // Assert
    assert!(!done);
    assert_eq!(found, vec![1]);
}

#[test]
fn test_paste_deliver_write_failure_restore_error_is_reported() {
    // Arrange
    let seams = delivery_seams(
        || Some(saved_state(Some("old"), 3)),
        |_text, _format| Err(PlatformError::Denied),
        |_state| Err(PlatformError::TimedOut),
        |_pid, _window_id| Ok(()),
    );

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("permission denied; clipboard restore failed: platform call timed out")
    );
}

#[test]
fn test_paste_deliver_post_failure_restore_error_is_reported() {
    // Arrange
    let seams = delivery_seams(
        || Some(saved_state(Some("old"), 3)),
        |_text, _format| Ok(()),
        |_state| Err(PlatformError::Unavailable),
        |_pid, _window_id| Err(PlatformError::TimedOut),
    );

    // Act
    let result = deliver_prepared_paste(&TARGET, &prepared("hello", "text"), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform call timed out; clipboard restore failed: platform service unavailable")
    );
}

#[test]
fn test_paste_deliver_restore_clipboard_state_propagates_errors() {
    // Act
    let write_failed = restore_clipboard_state_with(
        &saved_state(Some("old"), 1),
        |_text| Err(PlatformError::Denied),
        || Ok(()),
    );
    let clear_failed = restore_clipboard_state_with(
        &saved_state(None, 1),
        |_text| Ok(()),
        || Err(PlatformError::Unavailable),
    );

    // Assert
    assert_eq!(write_failed, Err(PlatformError::Denied));
    assert_eq!(clear_failed, Err(PlatformError::Unavailable));
}

#[test]
fn test_paste_deliver_collect_initial_states_empty_with_flag_returns_some() {
    // Arrange
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(|_pid, _window| CollectedStates {
        states: Some(Vec::new()),
        label: None,
        flag: true,
    });

    // Act
    let result = super::collect_initial_states(preserve_request(), AX_WINDOW, &seams);

    // Assert
    assert_eq!(result.map_err(|boxed| *boxed), Ok(Some(Vec::new())));
}

#[test]
fn test_paste_deliver_recollect_matching_states_rejects_length_mismatch() {
    // Arrange
    let first = [editor_state(1, "AXTextArea", "body", 4)];
    let mut seams = base_preserve_seams();
    seams.collect_states = Arc::new(|_pid, _window| CollectedStates {
        states: Some(vec![
            editor_state(1, "AXTextArea", "body", 4),
            editor_state(2, "AXTextArea", "body", 4),
        ]),
        label: None,
        flag: false,
    });

    // Act
    let result = super::recollect_matching_states(preserve_request(), AX_WINDOW, &first, &seams);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_paste_deliver_handles_equal_matches_identical_and_missing_handles() {
    // Act
    let identical = super::handles_equal(7, 7);
    let missing = super::handles_equal(u64::MAX - 1, u64::MAX);

    // Assert
    assert!(identical);
    assert!(!missing);
}

#[test]
fn test_paste_deliver_system_early_paths_are_safe_for_invalid_pid() {
    // Act
    let terminated = super::system_app_terminated(0);
    let focused = super::system_read_focused_ui(0);
    let explicit = super::system_explicit_action_window(0, WINDOW_ID);
    let preferred = super::system_preferred_window_from_list(0);

    // Assert
    assert!(terminated);
    assert_eq!(focused, FocusRead::Error(0));
    assert_eq!(explicit, None);
    assert_eq!(preferred, None);
}

#[test]
fn test_paste_deliver_system_handle_lookups_reject_missing_handles() {
    // Arrange
    let missing = ElementHandle(u64::MAX);

    // Act
    let host_window = super::system_host_window_id(missing);
    let value = super::system_string_value(missing);
    let selected = super::system_selected_text_range(missing);
    let web_area = super::system_web_area_ancestor(missing, 4);

    // Assert
    assert_eq!(host_window, None);
    assert_eq!(value, None);
    assert_eq!(selected, None);
    assert!(!web_area);
}

#[test]
fn test_paste_deliver_write_clipboard_for_format_md_refuses_without_write() {
    // Arrange
    let calls = AtomicUsize::new(0);

    // Act
    let result = write_clipboard_for_format(FORMAT_MD, "**hello**", |_text| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(1)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_write_clipboard_for_format_html_refuses_without_write() {
    // Arrange
    let calls = AtomicUsize::new(0);

    // Act
    let result = write_clipboard_for_format(FORMAT_HTML, "<p>hello</p>", |_text| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(1)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_write_clipboard_for_format_unknown_refuses_without_write() {
    // Arrange
    let calls = AtomicUsize::new(0);

    // Act
    let result = write_clipboard_for_format("rtf", "hello", |_text| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(1)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_paste_deliver_write_clipboard_for_format_text_propagates_write_error() {
    // Act
    let result =
        write_clipboard_for_format(FORMAT_TEXT, "hello", |_text| Err(PlatformError::Denied));

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_paste_deliver_write_clipboard_for_format_text_writes_exact_text() {
    // Arrange
    let written = Mutex::new(Vec::new());

    // Act
    let result = write_clipboard_for_format(FORMAT_TEXT, "hello\n😀", |text| {
        written
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(text.to_owned());
        Ok(42)
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        written
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone(),
        vec!["hello\n😀".to_owned()]
    );
}

#[test]
fn test_paste_deliver_system_frozen_focus_prep_contract_is_unbound_and_inactive() {
    // Arrange
    let host = MacPasteHost::system();

    // Act
    let bound = host.preparation_is_bound(&TARGET);
    host.complete_renderer_preparation(&TARGET);
    let activated = host.begin_activation(&ACTIVATION);
    host.end_activation(&ACTIVATION, activated);
    let frozen_bound = super::preparation_is_bound_frozen(&TARGET);
    super::complete_renderer_preparation_frozen(&TARGET);
    let frozen_activated = super::begin_activation_frozen(&ACTIVATION);
    super::end_activation_frozen(&ACTIVATION, frozen_activated);

    // Assert
    assert!(!bound);
    assert!(!activated);
    assert!(!frozen_bound);
    assert!(!frozen_activated);
}

#[test]
fn test_paste_deliver_core_seam_refuses_unbound_focus_prep() {
    // Arrange
    let host = MacPasteHost::with_seams(PasteSeams {
        explicit_keyboard_window: Arc::new(|_pid| Some(WINDOW)),
        pending_editor_write_guard: Arc::new(|_target, _operation| None),
        focused_text_element: Arc::new(|_pid| None),
        focused_native_text_element: Arc::new(|_target| None),
        ..super::system_seams()
    });
    let request = PasteRequest {
        pid: TARGET_PID,
        app: None,
        format: FORMAT_TEXT.to_owned(),
        screenshot_id: None,
        text: "hello".to_owned(),
        window_id: None,
    };
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = PasteControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = paste(&request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_FOCUS_PREP_UNBOUND));
    assert_eq!(ERROR_FOCUS_PREP_UNBOUND.len(), 93);
}

#[test]
fn test_paste_deliver_constants_pin_web_area_depth_and_no_value_code() {
    // Act / Assert
    assert_eq!(MAX_WEB_AREA_DEPTH, 64);
    assert_eq!(K_AX_ERROR_NO_VALUE, -25212);
    assert_eq!(
        classify_focused_read(K_AX_ERROR_NO_VALUE, None),
        FocusRead::NoValue
    );
}
