// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for ordered pid-scoped key batch delivery (RE4 RT39).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use cu_core::input::Cancellation;
use cu_core::input::press_key::{
    KeyDispatch, KeySpec, Modifiers, OpenPanelBaseline, PressKeyControl, PressKeyHost,
    PressKeyRequest, SelectAllOutcome, TextTarget, press_key,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::test_platform::TestPlatform;

use crate::input::post::EventSpec;

use super::{
    FLAG_ALT, FLAG_CMD, FLAG_CTRL, FLAG_SHIFT, KEYCODE_SPACE, KeycodeError, MacPressKeyHost,
    PressKeySeams, deliver_batch, deliver_batch_with, deliver_key, deliver_key_with, flags_for,
    is_text_role, key_event_specs, keycode_for_key, raise_outcome,
};

const TARGET_PID: i32 = 42;

fn assert_keycodes(pairs: &[(&str, u16)]) {
    for (key, expected) in pairs {
        assert_eq!(keycode_for_key(key), Ok(*expected), "key {key}");
    }
}

fn snapshot<T: Clone>(mutex: &Mutex<Vec<T>>) -> Vec<T> {
    mutex.lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn fail_first_post(count: &AtomicUsize) -> Result<(), PlatformError> {
    if count.fetch_add(1, Ordering::SeqCst) == 0 {
        Err(PlatformError::Unavailable)
    } else {
        Ok(())
    }
}

fn record_and_cancel(
    count: &AtomicUsize,
    flag: &Cancellation,
    sink: &Mutex<Vec<EventSpec>>,
    spec: &EventSpec,
) -> Result<(), PlatformError> {
    if count.fetch_add(1, Ordering::SeqCst) == 1 {
        flag.cancel();
    }
    sink.lock()
        .map(|mut guard| guard.push(*spec))
        .map_err(|_| PlatformError::Unavailable)
}

fn dispatch(spec: &str) -> KeyDispatch {
    KeyDispatch {
        token: spec.to_owned(),
        spec: KeySpec::parse(spec),
        background: true,
        panel_baseline: None,
        dispatch_at: None,
    }
}

fn menu_result() -> OkResult {
    let mut result = unverifiable();
    result.message = Some("menu".to_owned());
    result
}

fn counted_seams() -> (PressKeySeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..6).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let baseline = Arc::clone(&counts[0]);
    let menu = Arc::clone(&counts[1]);
    let focus = Arc::clone(&counts[2]);
    let select = Arc::clone(&counts[3]);
    let post = Arc::clone(&counts[4]);
    let raise = Arc::clone(&counts[5]);
    let seams = PressKeySeams {
        baseline: Arc::new(move |_pid| {
            baseline.fetch_add(1, Ordering::SeqCst);
            OpenPanelBaseline(3)
        }),
        menu: Arc::new(move |_pid, _shortcut| {
            menu.fetch_add(1, Ordering::SeqCst);
            Some(menu_result())
        }),
        focus: Arc::new(move |_pid| {
            focus.fetch_add(1, Ordering::SeqCst);
            Some(TextTarget(4))
        }),
        select: Arc::new(move |_pid, _target| {
            select.fetch_add(1, Ordering::SeqCst);
            SelectAllOutcome::Verified
        }),
        post: Arc::new(move |_pid, _spec| {
            post.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        raise: Arc::new(move |_pid| {
            raise.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
    };
    (seams, counts)
}

#[test]
fn test_key_batch_keycode_for_named_keys() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("space", KEYCODE_SPACE),
        ("return", 36),
        ("enter", 36),
        ("tab", 48),
        ("escape", 53),
        ("esc", 53),
        ("delete", 51),
        ("backspace", 51),
        ("forwarddelete", 117),
        ("forward_delete", 117),
        ("left", 123),
        ("right", 124),
        ("down", 125),
        ("up", 126),
        ("home", 115),
        ("end", 119),
        ("pageup", 116),
        ("pagedown", 121),
    ]);
    assert_eq!(KEYCODE_SPACE, 49);
}

#[test]
fn test_key_batch_keycode_for_letters() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("a", 0),
        ("s", 1),
        ("d", 2),
        ("f", 3),
        ("h", 4),
        ("g", 5),
        ("z", 6),
        ("x", 7),
        ("c", 8),
        ("v", 9),
        ("b", 11),
        ("q", 12),
        ("w", 13),
        ("e", 14),
        ("r", 15),
        ("y", 16),
        ("t", 17),
        ("o", 31),
        ("u", 32),
        ("i", 34),
        ("p", 35),
        ("l", 37),
        ("j", 38),
        ("k", 40),
        ("n", 45),
        ("m", 46),
    ]);
}

#[test]
fn test_key_batch_keycode_for_digits_and_punctuation() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("1", 18),
        ("2", 19),
        ("3", 20),
        ("4", 21),
        ("6", 22),
        ("5", 23),
        ("9", 25),
        ("7", 26),
        ("8", 28),
        ("0", 29),
        ("=", 24),
        ("+", 24),
        ("-", 27),
        ("]", 30),
        ("[", 33),
        ("'", 39),
        (";", 41),
        ("\\", 42),
        (",", 43),
        ("/", 44),
        (".", 47),
        ("`", 50),
    ]);
}

#[test]
fn test_key_batch_keycode_rejects_unknown_key() {
    // Arrange / Act
    let unknown = keycode_for_key("f13");
    let empty = keycode_for_key("");

    // Assert
    assert_eq!(unknown, Err(KeycodeError::UnsupportedKey("f13".to_owned())));
    assert_eq!(empty, Err(KeycodeError::UnsupportedKey(String::new())));
}

#[test]
fn test_key_batch_keycode_error_display_and_platform_mapping() {
    // Arrange
    let error = KeycodeError::UnsupportedKey("f13".to_owned());

    // Act
    let message = error.to_string();
    let mapped: PlatformError = error.into();

    // Assert
    assert_eq!(message, "unsupported key: f13");
    assert_eq!(mapped, PlatformError::Unavailable);
}

#[test]
fn test_key_batch_flags_for_modifiers() {
    // Arrange
    let none = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let cmd = Modifiers {
        cmd: true,
        ..Modifiers::default()
    };
    let all = Modifiers {
        cmd: true,
        ctrl: true,
        alt: true,
        shift: true,
    };

    // Act / Assert
    assert_eq!(flags_for(&none), 0);
    assert_eq!(flags_for(&shift), FLAG_SHIFT);
    assert_eq!(flags_for(&ctrl), FLAG_CTRL);
    assert_eq!(flags_for(&alt), FLAG_ALT);
    assert_eq!(flags_for(&cmd), FLAG_CMD);
    assert_eq!(
        flags_for(&all),
        FLAG_SHIFT | FLAG_CTRL | FLAG_ALT | FLAG_CMD
    );
    assert_eq!(
        (FLAG_SHIFT, FLAG_CTRL, FLAG_ALT, FLAG_CMD),
        (0x0002_0000, 0x0004_0000, 0x0008_0000, 0x0010_0000)
    );
}

#[test]
fn test_key_batch_event_specs_are_key_down_then_up_with_flags() {
    // Arrange
    let spec = KeySpec::parse("ctrl+a");
    let space = KeySpec::parse("space");

    // Act
    let chord = key_event_specs(&spec);
    let space_events = key_event_specs(&space);

    // Assert
    assert_eq!(
        chord,
        Ok(vec![
            EventSpec::Key {
                code: 0,
                key_down: true,
                flags: FLAG_CTRL,
            },
            EventSpec::Key {
                code: 0,
                key_down: false,
                flags: FLAG_CTRL,
            },
        ])
    );
    assert_eq!(
        space_events,
        Ok(vec![
            EventSpec::Key {
                code: KEYCODE_SPACE,
                key_down: true,
                flags: 0,
            },
            EventSpec::Key {
                code: KEYCODE_SPACE,
                key_down: false,
                flags: 0,
            },
        ])
    );
}

#[test]
fn test_key_batch_event_specs_rejects_unsupported_key() {
    // Arrange
    let spec = KeySpec::parse("f13");

    // Act
    let result = key_event_specs(&spec);

    // Assert
    assert_eq!(result, Err(KeycodeError::UnsupportedKey("f13".to_owned())));
}

#[test]
fn test_key_batch_deliver_key_with_rejects_non_positive_pid() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let zero = deliver_key_with(TARGET_PID, &dispatch("space"), |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let negative = deliver_key_with(0, &dispatch("space"), |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(zero, Ok(()));
    assert_eq!(negative, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 2);
}

#[test]
fn test_key_batch_deliver_key_with_zero_pid_rejects_without_posting() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(0, &dispatch("space"), |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_negative_pid_rejects_without_posting() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(-4, &dispatch("space"), |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_unsupported_key_returns_unavailable() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(TARGET_PID, &dispatch("f13"), |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_posts_down_then_up_to_pid() {
    // Arrange
    let posted: Mutex<Vec<(i32, EventSpec)>> = Mutex::new(Vec::new());

    // Act
    let result = deliver_key_with(TARGET_PID, &dispatch("space"), |pid, spec| {
        posted
            .lock()
            .map(|mut guard| guard.push((pid, *spec)))
            .map_err(|_| PlatformError::Unavailable)
    });

    // Assert
    assert_eq!(result, Ok(()));
    let seen = snapshot(&posted);
    assert_eq!(
        seen,
        vec![
            (
                TARGET_PID,
                EventSpec::Key {
                    code: KEYCODE_SPACE,
                    key_down: true,
                    flags: 0,
                },
            ),
            (
                TARGET_PID,
                EventSpec::Key {
                    code: KEYCODE_SPACE,
                    key_down: false,
                    flags: 0,
                },
            ),
        ]
    );
}

#[test]
fn test_key_batch_deliver_key_with_propagates_post_error() {
    // Arrange
    let count = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(TARGET_PID, &dispatch("space"), |_, _| {
        fail_first_post(&count)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_key_batch_deliver_batch_with_posts_tokens_in_order() {
    // Arrange
    let posted: Mutex<Vec<EventSpec>> = Mutex::new(Vec::new());
    let tokens = vec!["space".to_owned(), "a".to_owned()];

    // Act
    let result = deliver_batch_with(TARGET_PID, &tokens, |_, spec| {
        posted
            .lock()
            .map(|mut guard| guard.push(*spec))
            .map_err(|_| PlatformError::Unavailable)
    });

    // Assert
    assert_eq!(result, Ok(2));
    let seen = snapshot(&posted);
    assert_eq!(
        seen,
        vec![
            EventSpec::Key {
                code: KEYCODE_SPACE,
                key_down: true,
                flags: 0,
            },
            EventSpec::Key {
                code: KEYCODE_SPACE,
                key_down: false,
                flags: 0,
            },
            EventSpec::Key {
                code: 0,
                key_down: true,
                flags: 0,
            },
            EventSpec::Key {
                code: 0,
                key_down: false,
                flags: 0,
            },
        ]
    );
}

#[test]
fn test_key_batch_deliver_batch_with_empty_tokens_posts_nothing() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_batch_with(TARGET_PID, &[], |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(0));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_batch_with_rejects_zero_pid() {
    // Arrange
    let called = AtomicUsize::new(0);
    let tokens = vec!["space".to_owned()];

    // Act
    let result = deliver_batch_with(0, &tokens, |_, _| {
        called.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_batch_with_unsupported_token_returns_unavailable() {
    // Arrange
    let tokens = vec!["space".to_owned(), "f13".to_owned()];
    let posted = AtomicUsize::new(0);

    // Act
    let result = deliver_batch_with(TARGET_PID, &tokens, |_, _| {
        posted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(posted.load(Ordering::SeqCst), 2);
}

#[test]
fn test_key_batch_deliver_batch_with_propagates_post_error() {
    // Arrange
    let tokens = vec!["space".to_owned()];

    // Act
    let result = deliver_batch_with(TARGET_PID, &tokens, |_, _| Err(PlatformError::TimedOut));

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_key_batch_public_deliver_key_rejects_zero_pid() {
    // Arrange / Act
    let result = deliver_key(0, &dispatch("space"));

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_key_batch_public_deliver_batch_rejects_zero_pid() {
    // Arrange
    let tokens = vec!["space".to_owned()];

    // Act
    let result = deliver_batch(0, &tokens);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_key_batch_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacPressKeyHost::with_seams(seams);

    // Act
    let baseline = host.capture_open_panel_baseline(TARGET_PID);
    let menu = host.menu_command(TARGET_PID, "cmd+c");
    let focus = host.focused_text_target(TARGET_PID);
    let select = host.verified_select_all(TARGET_PID, &TextTarget(4));
    let deliver = host.deliver_key(TARGET_PID, &dispatch("space"));
    let raise = host.raise_app(TARGET_PID);

    // Assert
    assert_eq!(baseline, OpenPanelBaseline(3));
    assert_eq!(menu, Some(menu_result()));
    assert_eq!(focus, Some(TextTarget(4)));
    assert_eq!(select, SelectAllOutcome::Verified);
    assert_eq!(deliver, Ok(()));
    assert_eq!(raise, Ok(()));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1, 1, 1, 1, 2, 1]);
}

#[test]
fn test_key_batch_mac_host_system_builds_without_platform_calls() {
    // Arrange / Act
    let host = MacPressKeyHost::system();

    // Assert
    assert_eq!(format!("{host:?}"), "MacPressKeyHost");
}

#[test]
fn test_key_batch_route_batch_posts_in_order_on_the_pid_scoped_seam() {
    // Arrange
    let posted: Arc<Mutex<Vec<(i32, EventSpec)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&posted);
    let seams = PressKeySeams {
        baseline: Arc::new(|_pid| OpenPanelBaseline::default()),
        menu: Arc::new(|_pid, _shortcut| None),
        focus: Arc::new(|_pid| None),
        select: Arc::new(|_pid, _target| SelectAllOutcome::NotVerified),
        post: Arc::new(move |pid, spec| {
            sink.lock()
                .map(|mut guard| guard.push((pid, *spec)))
                .map_err(|_| PlatformError::Unavailable)
        }),
        raise: Arc::new(|_pid| Ok(())),
    };
    let host = MacPressKeyHost::with_seams(seams);
    let cancel = Cancellation::new();
    let clock = TestPlatform::new();
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = PressKeyRequest {
        pid: TARGET_PID,
        keys: "space a".to_owned(),
        activate: false,
        window_id: None,
        screenshot_id: None,
    };

    // Act
    let result = press_key(&request, &host, &control);

    // Assert
    assert_eq!(result, unverifiable());
    let seen = snapshot(&posted);
    assert_eq!(
        seen,
        vec![
            (
                TARGET_PID,
                EventSpec::Key {
                    code: KEYCODE_SPACE,
                    key_down: true,
                    flags: 0,
                },
            ),
            (
                TARGET_PID,
                EventSpec::Key {
                    code: KEYCODE_SPACE,
                    key_down: false,
                    flags: 0,
                },
            ),
            (
                TARGET_PID,
                EventSpec::Key {
                    code: 0,
                    key_down: true,
                    flags: 0,
                },
            ),
            (
                TARGET_PID,
                EventSpec::Key {
                    code: 0,
                    key_down: false,
                    flags: 0,
                },
            ),
        ]
    );
}

#[test]
fn test_key_batch_route_cancellation_posts_nothing_after_cancel() {
    // Arrange
    let posted: Arc<Mutex<Vec<EventSpec>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&posted);
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let count = Arc::new(AtomicUsize::new(0));
    let post_count = Arc::clone(&count);
    let seams = PressKeySeams {
        baseline: Arc::new(|_pid| OpenPanelBaseline::default()),
        menu: Arc::new(|_pid, _shortcut| None),
        focus: Arc::new(|_pid| None),
        select: Arc::new(|_pid, _target| SelectAllOutcome::NotVerified),
        post: Arc::new(move |_pid, spec| record_and_cancel(&post_count, &flag, &sink, spec)),
        raise: Arc::new(|_pid| Ok(())),
    };
    let host = MacPressKeyHost::with_seams(seams);
    let clock = TestPlatform::new();
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = PressKeyRequest {
        pid: TARGET_PID,
        keys: "space a".to_owned(),
        activate: false,
        window_id: None,
        screenshot_id: None,
    };

    // Act
    let result = press_key(&request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("cancelled"));
    let seen = snapshot(&posted);
    assert_eq!(seen.len(), 2);
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn test_key_batch_is_text_role_recognises_text_roles() {
    // Arrange / Act
    let area = is_text_role("AXTextArea");
    let field = is_text_role("AXTextField");
    let button = is_text_role("AXButton");

    // Assert
    assert!(area);
    assert!(field);
    assert!(!button);
}

#[test]
fn test_key_batch_raise_outcome_maps_the_system_result() {
    // Arrange / Act
    let raised = raise_outcome(true);
    let refused = raise_outcome(false);

    // Assert
    assert_eq!(raised, Ok(()));
    assert_eq!(refused, Err(PlatformError::Denied));
}
