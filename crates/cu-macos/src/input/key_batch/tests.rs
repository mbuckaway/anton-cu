// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for ordered pid-scoped key batch delivery (RE4 RT39).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::input::Cancellation;
use cu_core::input::press_key::{
    INTER_KEY_GAP, KEY_HOLD, KeyDispatch, KeySpec, Modifiers, OpenPanelBaseline, PressKeyControl,
    PressKeyHost, PressKeyRequest, SelectAllOutcome, TextTarget, batch_delivery_result, press_key,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::test_platform::TestPlatform;

use crate::input::post::EventSpec;

use super::{
    BATCH_INTER_KEY_GAP, BaselineBackend, BatchDeliverySeams, FLAG_ALT, FLAG_CAPS_LOCK, FLAG_CMD,
    FLAG_CTRL, FLAG_FN, FLAG_SHIFT, KEYCODE_SPACE, KeyDslError, KeycodeError, MacPressKeyHost,
    MenuShortcutAttributes, PanelObservation, PanelVerifyInputs, ParsedKeyDsl, PressKeySeams,
    WITNESS_RETRY_DELAY, baseline_still_matches_with, capture_open_panel_baseline_with,
    deliver_key_batch_with, deliver_key_with, dispatch_menu_command_with, find_menu_shortcut_with,
    flags_for, is_text_role, key_event_specs, keycode_for_key, log_open_panel_witness,
    menu_shortcut_matches, native_window_is_panel_free_with, normalize_key_dsl, parse_key_dsl,
    raise_outcome, selection_covers_entire_value, verified_select_all_with,
    verify_explicit_open_panel_result,
};
use crate::ffi::AxSheetsState;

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
    let unknown = keycode_for_key("f25");
    let empty = keycode_for_key("");

    // Assert
    assert_eq!(unknown, Err(KeycodeError::UnsupportedKey("f25".to_owned())));
    assert_eq!(empty, Err(KeycodeError::UnsupportedKey(String::new())));
}

#[test]
fn test_key_batch_keycode_for_documented_function_keys() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("f1", 122),
        ("f2", 120),
        ("f3", 99),
        ("f4", 118),
        ("f5", 96),
        ("f6", 97),
        ("f7", 98),
        ("f8", 100),
        ("f9", 101),
        ("f10", 109),
        ("f11", 103),
        ("f12", 111),
        ("f13", 105),
        ("f14", 107),
        ("f15", 113),
        ("f16", 106),
        ("f17", 64),
        ("f18", 79),
        ("f19", 80),
        ("f20", 90),
    ]);
}

#[test]
fn test_key_batch_keycode_for_documented_keypad_keys() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("kp_decimal", 65),
        ("numpad_decimal", 65),
        ("kp_multiply", 67),
        ("numpad_multiply", 67),
        ("kp_plus", 69),
        ("kp_add", 69),
        ("numpad_plus", 69),
        ("kp_clear", 71),
        ("kp_delete", 71),
        ("numpad_clear", 71),
        ("clear", 71),
        ("kp_divide", 75),
        ("numpad_divide", 75),
        ("kp_enter", 76),
        ("numpad_enter", 76),
        ("kp_minus", 78),
        ("kp_subtract", 78),
        ("numpad_minus", 78),
        ("kp_equals", 81),
        ("kp_equal", 81),
        ("numpad_equals", 81),
        ("kp_0", 82),
        ("numpad_0", 82),
        ("kp_7", 89),
        ("numpad_7", 89),
        ("kp_8", 91),
        ("numpad_8", 91),
        ("kp_9", 92),
        ("numpad_9", 92),
    ]);
}

#[test]
fn test_key_batch_keycode_for_documented_aliases() {
    // Arrange / Act / Assert
    assert_keycodes(&[
        ("exclam", 18),
        ("at", 19),
        ("numbersign", 20),
        ("dollar", 21),
        ("asciicircum", 22),
        ("percent", 23),
        ("equals", 24),
        ("equal", 24),
        ("parenleft", 25),
        ("ampersand", 26),
        ("minus", 27),
        ("underscore", 27),
        ("asterisk", 28),
        ("parenright", 29),
        ("rightbracket", 30),
        ("bracketright", 30),
        ("braceright", 30),
        ("leftbracket", 33),
        ("bracketleft", 33),
        ("braceleft", 33),
        ("return", 36),
        ("ret", 36),
        ("linefeed", 36),
        ("quote", 39),
        ("apostrophe", 39),
        ("quotedbl", 39),
        ("semicolon", 41),
        ("colon", 41),
        ("backslash", 42),
        ("bar", 42),
        ("comma", 43),
        ("less", 43),
        ("slash", 44),
        ("question", 44),
        ("period", 47),
        ("greater", 47),
        ("tab", 48),
        ("iso_left_tab", 48),
        ("space", 49),
        ("grave", 50),
        ("asciitilde", 50),
        ("delete", 51),
        ("backspace", 51),
        ("bs", 51),
        ("escape", 53),
        ("esc", 53),
        ("menu", 110),
        ("help", 114),
        ("home", 115),
        ("begin", 115),
        ("pageup", 116),
        ("page_up", 116),
        ("prior", 116),
        ("pgup", 116),
        ("forwarddelete", 117),
        ("forward_delete", 117),
        ("fwddelete", 117),
        ("del", 117),
        ("end", 119),
        ("pagedown", 121),
        ("page_down", 121),
        ("next", 121),
        ("pgdn", 121),
        ("pgdown", 121),
        ("left", 123),
        ("right", 124),
        ("down", 125),
        ("up", 126),
    ]);
}

#[test]
fn test_key_batch_normalize_key_dsl_orders_and_canonicalizes() {
    // Act
    let trimmed = normalize_key_dsl("  CMD+O  ");
    let command = normalize_key_dsl("command+o");
    let reversed = normalize_key_dsl("o+cmd");
    let dash = normalize_key_dsl("cmd-o");
    let aliases = normalize_key_dsl("super_l+o");
    let ordered = normalize_key_dsl("shift+cmd+a");
    let all = normalize_key_dsl("ctrl+alt+cmd+shift+a");

    // Assert
    assert_eq!(
        (
            trimmed.as_str(),
            command.as_str(),
            reversed.as_str(),
            dash.as_str(),
            aliases.as_str()
        ),
        ("cmd+o", "cmd+o", "cmd+o", "cmd+o", "cmd+o")
    );
    assert_eq!(ordered, "cmd+shift+a");
    assert_eq!(all, "cmd+shift+alt+ctrl+a");
}

#[test]
fn test_key_batch_normalize_key_dsl_handles_meta_aliases_and_empties() {
    // Act
    let meta = normalize_key_dsl("meta+o");
    let lower = normalize_key_dsl("A");
    let empty = normalize_key_dsl("  ");

    // Assert
    assert_eq!(meta, "cmd+o");
    assert_eq!(lower, "a");
    assert_eq!(empty, "");
}

#[test]
fn test_key_batch_parse_key_dsl_single_keys_and_shifted_symbols() {
    // Act
    let letter = parse_key_dsl("a");
    let shifted = parse_key_dsl("!");
    let dash = parse_key_dsl("-");
    let chord = parse_key_dsl("cmd+o");
    let shifted_chord = parse_key_dsl("cmd+!");

    // Assert
    assert_eq!(
        letter,
        Ok(ParsedKeyDsl {
            keycode: 0,
            flags: 0
        })
    );
    assert_eq!(
        shifted,
        Ok(ParsedKeyDsl {
            keycode: 18,
            flags: FLAG_SHIFT,
        })
    );
    assert_eq!(
        dash,
        Ok(ParsedKeyDsl {
            keycode: 27,
            flags: 0
        })
    );
    assert_eq!(
        chord,
        Ok(ParsedKeyDsl {
            keycode: 31,
            flags: FLAG_CMD,
        })
    );
    assert_eq!(
        shifted_chord,
        Ok(ParsedKeyDsl {
            keycode: 18,
            flags: FLAG_CMD | FLAG_SHIFT,
        })
    );
}

#[test]
fn test_key_batch_parse_key_dsl_modifier_aliases_and_flags() {
    // Act
    let cmd_l = parse_key_dsl("cmd_l+a");
    let cmd_r = parse_key_dsl("cmd_r+a");
    let shift_l = parse_key_dsl("shift_l+a");
    let opt = parse_key_dsl("option+a");
    let alt_l = parse_key_dsl("alt_l+a");
    let control = parse_key_dsl("control_r+a");
    let function = parse_key_dsl("fn+a");
    let caps = parse_key_dsl("caps_lock+a");

    // Assert
    assert_eq!(
        (cmd_l, cmd_r),
        (
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_CMD,
            }),
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_CMD,
            })
        )
    );
    assert_eq!(
        (shift_l, opt, alt_l, control),
        (
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_SHIFT,
            }),
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_ALT,
            }),
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_ALT,
            }),
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_CTRL,
            })
        )
    );
    assert_eq!(
        (function, caps),
        (
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_FN,
            }),
            Ok(ParsedKeyDsl {
                keycode: 0,
                flags: FLAG_CAPS_LOCK,
            })
        )
    );
}

#[test]
fn test_key_batch_parse_key_dsl_uses_documented_aliases() {
    // Act
    let enter = parse_key_dsl("ENTER");
    let page_up = parse_key_dsl("page_up");
    let kp_plus = parse_key_dsl("numpad_plus");
    let f13 = parse_key_dsl("f13");

    // Assert
    assert_eq!(
        enter,
        Ok(ParsedKeyDsl {
            keycode: 36,
            flags: 0
        })
    );
    assert_eq!(
        page_up,
        Ok(ParsedKeyDsl {
            keycode: 116,
            flags: 0
        })
    );
    assert_eq!(
        kp_plus,
        Ok(ParsedKeyDsl {
            keycode: 69,
            flags: 0
        })
    );
    assert_eq!(
        f13,
        Ok(ParsedKeyDsl {
            keycode: 105,
            flags: 0
        })
    );
}

#[test]
fn test_key_batch_parse_key_dsl_empty_is_the_empty_error() {
    // Act
    let result = parse_key_dsl("   ");
    let plus = parse_key_dsl("+");

    // Assert
    assert_eq!(result, Err(KeyDslError::Empty));
    assert_eq!(
        plus,
        Ok(ParsedKeyDsl {
            keycode: 24,
            flags: FLAG_SHIFT
        })
    );
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("empty key DSL".to_owned())
    );
}

#[test]
fn test_key_batch_parse_key_dsl_lone_modifier_is_the_only_modifiers_error() {
    // Act
    let result = parse_key_dsl("CMD");

    // Assert
    assert_eq!(
        result,
        Err(KeyDslError::OnlyModifiers {
            token: "cmd".to_owned(),
        })
    );
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("`cmd` has only modifiers, no main key".to_owned())
    );
}

#[test]
fn test_key_batch_parse_key_dsl_unknown_key_reports_the_part_and_token() {
    // Act
    let result = parse_key_dsl("cmd+notakey");

    // Assert
    assert_eq!(
        result,
        Err(KeyDslError::UnknownKey {
            part: "notakey".to_owned(),
            token: "cmd+notakey".to_owned(),
        })
    );
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("unknown key `notakey` in `cmd+notakey`".to_owned())
    );
}

#[test]
fn test_key_batch_parse_key_dsl_unknown_modifier_reports_the_part_and_token() {
    // Act
    let result = parse_key_dsl("bogus+a");

    // Assert
    assert_eq!(
        result,
        Err(KeyDslError::UnknownModifier {
            part: "bogus".to_owned(),
            token: "bogus+a".to_owned(),
        })
    );
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("unknown modifier `bogus` in `bogus+a`".to_owned())
    );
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
    let spec = KeySpec::parse("f25");

    // Act
    let result = key_event_specs(&spec);

    // Assert
    assert_eq!(result, Err(KeycodeError::UnsupportedKey("f25".to_owned())));
}

#[test]
fn test_key_batch_deliver_key_with_rejects_non_positive_pid() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let zero = deliver_key_with(
        TARGET_PID,
        &dispatch("space"),
        |_, _| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_| {},
    );
    let negative = deliver_key_with(
        0,
        &dispatch("space"),
        |_, _| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_| {},
    );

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
    let result = deliver_key_with(
        0,
        &dispatch("space"),
        |_, _| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_| {},
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_negative_pid_rejects_without_posting() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(
        -4,
        &dispatch("space"),
        |_, _| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_| {},
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_unsupported_key_returns_unavailable() {
    // Arrange
    let called = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(
        TARGET_PID,
        &dispatch("f25"),
        |_, _| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
        |_| {},
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_key_batch_deliver_key_with_posts_down_then_up_to_pid() {
    // Arrange
    let posted: Mutex<Vec<(i32, EventSpec)>> = Mutex::new(Vec::new());

    // Act
    let result = deliver_key_with(
        TARGET_PID,
        &dispatch("space"),
        |pid, spec| {
            posted
                .lock()
                .map(|mut guard| guard.push((pid, *spec)))
                .map_err(|_| PlatformError::Unavailable)
        },
        |_| {},
    );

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
    let result = deliver_key_with(
        TARGET_PID,
        &dispatch("space"),
        |_, _| fail_first_post(&count),
        |_| {},
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_key_batch_deliver_key_with_holds_key_and_gaps_after_key_up() {
    // Arrange
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Post(bool),
        Sleep(Duration),
    }
    let steps = Mutex::new(Vec::new());

    // Act
    let result = deliver_key_with(
        TARGET_PID,
        &dispatch("space"),
        |_, spec| {
            let key_down = matches!(spec, EventSpec::Key { key_down: true, .. });
            steps
                .lock()
                .map(|mut guard| guard.push(Step::Post(key_down)))
                .map_err(|_| PlatformError::Unavailable)
        },
        |duration| {
            if let Ok(mut guard) = steps.lock() {
                guard.push(Step::Sleep(duration));
            }
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        snapshot(&steps),
        vec![
            Step::Post(true),
            Step::Sleep(KEY_HOLD),
            Step::Post(false),
            Step::Sleep(INTER_KEY_GAP),
        ]
    );
    assert_eq!(KEY_HOLD, Duration::from_millis(100));
    assert_eq!(INTER_KEY_GAP, Duration::from_millis(70));
}

#[test]
fn test_key_batch_deliver_key_with_does_not_sleep_after_post_error() {
    // Arrange
    let sleeps = Mutex::new(Vec::new());
    let count = AtomicUsize::new(0);

    // Act
    let result = deliver_key_with(
        TARGET_PID,
        &dispatch("space"),
        |_, _| fail_first_post(&count),
        |duration| {
            if let Ok(mut guard) = sleeps.lock() {
                guard.push(duration);
            }
        },
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert!(snapshot(&sleeps).is_empty());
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
    assert_eq!(
        result,
        batch_delivery_result(&["space".to_owned(), "a".to_owned()])
    );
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

fn shortcut_attrs(
    cmd_char: Option<&str>,
    virtual_key: Option<u16>,
    modifiers: Option<i64>,
) -> MenuShortcutAttributes {
    MenuShortcutAttributes {
        cmd_char: cmd_char.map(str::to_owned),
        virtual_key,
        modifiers,
    }
}

fn batch_tokens(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn ok_batch(verified: Option<bool>) -> OkResult {
    let mut result = unverifiable();
    result.verified = verified;
    result
}

fn failed_batch(error: Option<&str>) -> OkResult {
    let mut result = unverifiable();
    result.ok = false;
    result.verified = None;
    result.effect = None;
    result.verification_required = None;
    result.error = error.map(str::to_owned);
    result
}

fn key_result(
    verified: Option<bool>,
    message: Option<&str>,
    user_intervened: Option<bool>,
    backend: Option<&str>,
    window_id: Option<i64>,
) -> OkResult {
    let mut result = unverifiable();
    result.verified = verified;
    result.message = message.map(str::to_owned);
    result.user_intervened = user_intervened;
    result.used_backend = backend.map(str::to_owned);
    result.window_id = window_id;
    result
}

#[test]
fn test_key_batch_menu_shortcut_matches_virtual_key_and_command_modifiers() {
    // Arrange
    let item = shortcut_attrs(None, Some(31), Some(0));

    // Act
    let matched = menu_shortcut_matches(&item, 31, FLAG_CMD);
    let wrong_key = menu_shortcut_matches(&item, 0, FLAG_CMD);

    // Assert
    assert!(matched);
    assert!(!wrong_key);
}

#[test]
fn test_key_batch_menu_shortcut_matches_command_character() {
    // Arrange
    let item = shortcut_attrs(Some("O"), None, Some(0));

    // Act
    let matched = menu_shortcut_matches(&item, 31, FLAG_CMD);

    // Assert
    assert!(matched);
}

#[test]
fn test_key_batch_menu_shortcut_matches_shifted_character_and_modifiers() {
    // Arrange
    let item = shortcut_attrs(Some("!"), None, Some(1));

    // Act
    let matched = menu_shortcut_matches(&item, 18, FLAG_CMD | FLAG_SHIFT);
    let missing_shift = menu_shortcut_matches(&item, 18, FLAG_CMD);

    // Assert
    assert!(matched);
    assert!(!missing_shift);
}

#[test]
fn test_key_batch_menu_shortcut_matches_no_command_modifier() {
    // Arrange
    let item = shortcut_attrs(Some("o"), None, Some(8));

    // Act
    let matched = menu_shortcut_matches(&item, 31, 0);
    let with_command = menu_shortcut_matches(&item, 31, FLAG_CMD);

    // Assert
    assert!(matched);
    assert!(!with_command);
}

#[test]
fn test_key_batch_menu_shortcut_rejects_missing_shortcut_and_negative_modifiers() {
    // Arrange
    let empty = shortcut_attrs(None, None, Some(0));
    let negative = shortcut_attrs(Some("o"), None, Some(-1));

    // Act
    let none = menu_shortcut_matches(&empty, 31, FLAG_CMD);
    let bad_modifiers = menu_shortcut_matches(&negative, 31, FLAG_CMD);

    // Assert
    assert!(!none);
    assert!(!bad_modifiers);
}

fn menu_children(id: &u64) -> Vec<u64> {
    match *id {
        1 => vec![2],
        2 => vec![3],
        3 => vec![4, 5],
        _ => Vec::new(),
    }
}

fn menu_role(id: &u64) -> Option<String> {
    match *id {
        1 => Some("AXMenuBar".to_owned()),
        2 => Some("AXMenuBarItem".to_owned()),
        3 => Some("AXMenu".to_owned()),
        4 | 5 => Some("AXMenuItem".to_owned()),
        _ => None,
    }
}

fn menu_shortcut(id: &u64) -> MenuShortcutAttributes {
    match *id {
        4 => shortcut_attrs(Some("o"), None, Some(0)),
        _ => shortcut_attrs(None, None, Some(0)),
    }
}

#[test]
fn test_key_batch_find_menu_shortcut_with_finds_the_matching_item() {
    // Act
    let found =
        find_menu_shortcut_with(1_u64, 31, FLAG_CMD, menu_children, menu_role, menu_shortcut);

    // Assert
    assert_eq!(found, Some(4));
}

#[test]
fn test_key_batch_find_menu_shortcut_with_missing_shortcut_returns_none() {
    // Act
    let found = find_menu_shortcut_with(1_u64, 0, 0, menu_children, menu_role, menu_shortcut);

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_key_batch_dispatch_menu_command_with_parse_error_returns_failure() {
    // Arrange
    let looked_up = std::cell::Cell::new(false);

    // Act
    let result = dispatch_menu_command_with(
        TARGET_PID,
        "cmd",
        |_keycode, _flags| {
            looked_up.set(true);
            Some(1_u64)
        },
        |_item| Ok(()),
    );

    // Assert
    assert!(!looked_up.get());
    assert!(matches!(result, Some(ref value) if !value.ok));
    assert_eq!(
        result.and_then(|value| value.error),
        Some("`cmd` has only modifiers, no main key".to_owned())
    );
}

#[test]
fn test_key_batch_dispatch_menu_command_with_no_item_returns_none() {
    // Act
    let result =
        dispatch_menu_command_with(TARGET_PID, "cmd+o", |_keycode, _flags| None, |_item| Ok(()));

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_key_batch_dispatch_menu_command_with_success_returns_confirmed_menu_result() {
    // Arrange
    let seen = std::cell::Cell::new((0_u16, 0_u64));

    // Act
    let result = dispatch_menu_command_with(
        TARGET_PID,
        "cmd+o",
        |keycode, flags| {
            seen.set((keycode, flags));
            Some(7_u64)
        },
        |item| match item {
            7 => Ok(()),
            _ => Err(PlatformError::Denied),
        },
    );

    // Assert
    assert_eq!(seen.get(), (31, FLAG_CMD));
    assert_eq!(
        result,
        Some(crate::input::secondary_action::confirmed_menu_result())
    );
}

#[test]
fn test_key_batch_dispatch_menu_command_with_press_error_returns_failure() {
    // Act
    let result = dispatch_menu_command_with(
        TARGET_PID,
        "cmd+o",
        |_keycode, _flags| Some(7_u64),
        |_item| Err(PlatformError::Denied),
    );

    // Assert
    assert!(matches!(result, Some(ref value) if !value.ok));
    assert_eq!(
        result.and_then(|value| value.error),
        Some("permission denied".to_owned())
    );
}

#[test]
fn test_key_batch_selection_covers_entire_value_checks_bounds() {
    // Act
    let whole = selection_covers_entire_value(0, 3, "abc");
    let partial = selection_covers_entire_value(0, 2, "abc");
    let offset = selection_covers_entire_value(1, 2, "abc");
    let empty = selection_covers_entire_value(0, 0, "");
    let emoji = selection_covers_entire_value(0, 3, "a\u{1f600}");

    // Assert
    assert!(whole);
    assert!(!partial);
    assert!(!offset);
    assert!(empty);
    assert!(emoji);
}

#[test]
fn test_key_batch_verified_select_all_with_existing_full_selection_verifies() {
    // Arrange
    let wrote = std::cell::Cell::new(false);
    let backend = super::SelectAllBackend {
        read_value: &|_target| Some("abc".to_owned()),
        read_range: &|_target| Some((0, 3)),
        write_range: &|_target, _location, _length| {
            wrote.set(true);
            Ok(())
        },
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::Verified);
    assert!(!wrote.get());
}

#[test]
fn test_key_batch_verified_select_all_with_writes_range_and_verifies_readback() {
    // Arrange
    let calls = std::cell::Cell::new(0_usize);
    let written = std::cell::Cell::new((0_usize, 0_usize));
    let backend = super::SelectAllBackend {
        read_value: &|_target| Some("abc".to_owned()),
        read_range: &|_target| {
            let call = calls.get() + 1;
            calls.set(call);
            match call {
                1 => Some((0, 1)),
                _ => Some((0, 3)),
            }
        },
        write_range: &|_target, location, length| {
            written.set((location, length));
            Ok(())
        },
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::Verified);
    assert_eq!(written.get(), (0, 3));
}

#[test]
fn test_key_batch_verified_select_all_with_write_error_is_unverified() {
    // Arrange
    let backend = super::SelectAllBackend {
        read_value: &|_target| Some("abc".to_owned()),
        read_range: &|_target| Some((0, 1)),
        write_range: &|_target, _location, _length| Err(PlatformError::Denied),
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::NotVerified);
}

#[test]
fn test_key_batch_verified_select_all_with_partial_readback_is_unverified() {
    // Arrange
    let backend = super::SelectAllBackend {
        read_value: &|_target| Some("abc".to_owned()),
        read_range: &|_target| Some((0, 1)),
        write_range: &|_target, _location, _length| Ok(()),
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::NotVerified);
}

#[test]
fn test_key_batch_verified_select_all_with_missing_value_is_unverified() {
    // Arrange
    let wrote = std::cell::Cell::new(false);
    let backend = super::SelectAllBackend {
        read_value: &|_target| None,
        read_range: &|_target| Some((0, 0)),
        write_range: &|_target, _location, _length| {
            wrote.set(true);
            Ok(())
        },
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::NotVerified);
    assert!(!wrote.get());
}

fn flat_children(id: &u64) -> Vec<u64> {
    match *id {
        1 => vec![2],
        2 => vec![3],
        _ => Vec::new(),
    }
}

#[test]
fn test_key_batch_native_window_is_panel_free_with_empty_tree_is_true() {
    // Act
    let free =
        native_window_is_panel_free_with(&3_u64, 2, &flat_children, &|_id| AxSheetsState::Empty);

    // Assert
    assert!(free);
}

#[test]
fn test_key_batch_native_window_is_panel_free_with_child_sheet_is_false() {
    // Act
    let free = native_window_is_panel_free_with(&1_u64, 2, &flat_children, &|id| match id {
        3 => AxSheetsState::PresentOrInvalid,
        _ => AxSheetsState::Empty,
    });

    // Assert
    assert!(!free);
}

#[test]
fn test_key_batch_native_window_is_panel_free_with_sheets_error_is_false() {
    // Act
    let free = native_window_is_panel_free_with(&1_u64, 2, &flat_children, &|id| match id {
        2 => AxSheetsState::Error(-25204),
        _ => AxSheetsState::Empty,
    });

    // Assert
    assert!(!free);
}

#[test]
fn test_key_batch_native_window_is_panel_free_with_depth_exhausted_is_false() {
    // Act
    let free =
        native_window_is_panel_free_with(&1_u64, 1, &flat_children, &|_id| AxSheetsState::Empty);

    // Assert
    assert!(!free);
}

fn baseline_success_backend<'a>(
    log: &'a dyn Fn(&str),
    register: &'a dyn Fn(u64, i32, u32) -> u64,
) -> BaselineBackend<'a> {
    BaselineBackend {
        gate: &|_pid, _window| true,
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::Empty,
        children: &|_handle| Vec::new(),
        register,
        log,
    }
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_non_open_shortcut_returns_none() {
    // Arrange
    let called = std::cell::Cell::new(false);
    let backend = BaselineBackend {
        gate: &|_pid, _window| {
            called.set(true);
            true
        },
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::Empty,
        children: &|_handle| Vec::new(),
        register: &|_handle, _pid, _window| 11,
        log: &|_message| {},
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+c", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
    assert!(!called.get());
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_missing_window_id_returns_none() {
    // Arrange
    let backend = baseline_success_backend(&|_message| {}, &|_handle, _pid, _window| 11);

    // Act
    let none = capture_open_panel_baseline_with("cmd+o", TARGET_PID, None, &backend);
    let zero = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(0), &backend);

    // Assert
    assert_eq!(none, None);
    assert_eq!(zero, None);
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_gate_false_returns_none() {
    // Arrange
    let backend = BaselineBackend {
        gate: &|_pid, _window| false,
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::Empty,
        children: &|_handle| Vec::new(),
        register: &|_handle, _pid, _window| 11,
        log: &|_message| {},
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_missing_window_returns_none() {
    // Arrange
    let backend = BaselineBackend {
        gate: &|_pid, _window| true,
        window: &|_pid, _window| None,
        sheets: &|_handle| AxSheetsState::Empty,
        children: &|_handle| Vec::new(),
        register: &|_handle, _pid, _window| 11,
        log: &|_message| {},
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_panel_free_logs_and_registers() {
    // Arrange
    let message = std::cell::RefCell::new(String::new());
    let log = |value: &str| *message.borrow_mut() = value.to_owned();
    let backend = baseline_success_backend(&log, &|handle, pid, window| {
        assert_eq!((handle, pid, window), (7, TARGET_PID, 9));
        11
    });

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, Some(OpenPanelBaseline(11)));
    assert_eq!(
        message.borrow().as_str(),
        "open-panel-baseline window=9 captured"
    );
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_present_sheets_logs() {
    // Arrange
    let message = std::cell::RefCell::new(String::new());
    let log = |value: &str| *message.borrow_mut() = value.to_owned();
    let backend = BaselineBackend {
        gate: &|_pid, _window| true,
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::PresentOrInvalid,
        children: &|_handle| Vec::new(),
        register: &|_handle, _pid, _window| 11,
        log: &log,
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
    assert_eq!(
        message.borrow().as_str(),
        "open-panel-baseline window=9 sheets=present-or-invalid"
    );
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_sheets_error_logs() {
    // Arrange
    let message = std::cell::RefCell::new(String::new());
    let log = |value: &str| *message.borrow_mut() = value.to_owned();
    let backend = BaselineBackend {
        gate: &|_pid, _window| true,
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::Error(-25204),
        children: &|_handle| Vec::new(),
        register: &|_handle, _pid, _window| 11,
        log: &log,
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
    assert_eq!(
        message.borrow().as_str(),
        "open-panel-baseline window=9 sheets-error=-25204"
    );
}

#[test]
fn test_key_batch_capture_open_panel_baseline_with_busy_tree_logs() {
    // Arrange
    let message = std::cell::RefCell::new(String::new());
    let log = |value: &str| *message.borrow_mut() = value.to_owned();
    let backend = BaselineBackend {
        gate: &|_pid, _window| true,
        window: &|_pid, _window| Some(7_u64),
        sheets: &|_handle| AxSheetsState::Empty,
        children: &|handle| match handle {
            7 => vec![8],
            _ => vec![9],
        },
        register: &|_handle, _pid, _window| 11,
        log: &log,
    };

    // Act
    let baseline = capture_open_panel_baseline_with("cmd+o", TARGET_PID, Some(9), &backend);

    // Assert
    assert_eq!(baseline, None);
    assert_eq!(
        message.borrow().as_str(),
        "open-panel-baseline window=9 native-tree-not-proven-free"
    );
}

#[test]
fn test_key_batch_baseline_still_matches_with_same_and_different_handles() {
    // Arrange
    let same_log = std::cell::RefCell::new(String::new());
    let diff_log = std::cell::RefCell::new(String::new());
    let none_log = std::cell::RefCell::new(String::new());

    // Act
    let same = baseline_still_matches_with(9, Some(7), 7, &|value| {
        *same_log.borrow_mut() = value.to_owned();
    });
    let different = baseline_still_matches_with(9, Some(8), 7, &|value| {
        *diff_log.borrow_mut() = value.to_owned();
    });
    let unavailable = baseline_still_matches_with(9, None, 7, &|value| {
        *none_log.borrow_mut() = value.to_owned();
    });

    // Assert
    assert!(same);
    assert_eq!(
        same_log.borrow().as_str(),
        "open-panel-baseline window=9 recheck=same"
    );
    assert!(!different);
    assert_eq!(
        diff_log.borrow().as_str(),
        "open-panel-baseline window=9 recheck=different"
    );
    assert!(!unavailable);
    assert_eq!(
        none_log.borrow().as_str(),
        "open-panel-baseline window=9 recheck=unavailable"
    );
}

#[test]
fn test_key_batch_log_open_panel_witness_only_logs_cmd_o() {
    // Arrange
    let message = std::cell::RefCell::new(String::new());
    let log = |value: &str| *message.borrow_mut() = value.to_owned();

    // Act
    log_open_panel_witness("cmd+c", Some(9), true, false, &log);
    let skipped = message.borrow().clone();
    log_open_panel_witness("CMD+O", Some(9), true, true, &log);

    // Assert
    assert_eq!(skipped, "");
    assert_eq!(
        message.borrow().as_str(),
        "open-panel-witness window=9 absent=true delivered=true"
    );
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_skips_other_keys() {
    // Arrange
    let observed = std::cell::Cell::new(false);
    let inputs = PanelVerifyInputs {
        keys: "cmd+c",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &|_window| {
            observed.set(true);
            Some(PanelObservation {
                host: Some(9),
                observed: true,
            })
        },
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(false), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(verified, result);
    assert!(!observed.get());
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_skips_missing_window_or_failed_result() {
    // Arrange
    let observed = std::cell::Cell::new(false);
    let observe = |_window| {
        observed.set(true);
        None
    };
    let base = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: None,
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &observe,
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let no_window = key_result(Some(false), None, None, None, None);
    let failed_inputs = PanelVerifyInputs {
        window_id: Some(9),
        ..base
    };
    let mut failed = key_result(Some(false), None, None, None, None);
    failed.ok = false;

    // Act
    let none_result = verify_explicit_open_panel_result(&no_window, &base);
    let failed_result = verify_explicit_open_panel_result(&failed, &failed_inputs);

    // Assert
    assert_eq!(none_result, no_window);
    assert_eq!(failed_result, failed);
    assert!(!observed.get());
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_retries_three_times_and_confirms() {
    // Arrange
    let attempts = std::cell::Cell::new(0_usize);
    let sleeps = std::cell::RefCell::new(Vec::new());
    let observe = |_window: u32| {
        let next = attempts.get() + 1;
        attempts.set(next);
        match next {
            3 => Some(PanelObservation {
                host: Some(9),
                observed: true,
            }),
            _ => None,
        }
    };
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &observe,
        sleep: &|duration| sleeps.borrow_mut().push(duration),
        log: &|_message| {},
    };
    let result = key_result(Some(false), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(attempts.get(), 3);
    assert_eq!(
        *sleeps.borrow(),
        vec![WITNESS_RETRY_DELAY, WITNESS_RETRY_DELAY]
    );
    assert_eq!(verified.verified, Some(true));
    assert_eq!(verified.effect.as_deref(), Some("confirmed"));
    assert_eq!(verified.verification_required, None);
    assert_eq!(
        verified.message.as_deref(),
        Some("new native file panel observed on requested window 9")
    );
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_reports_other_window() {
    // Arrange
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: false,
        baseline_still_matches: &|| true,
        observe: &|_window| {
            Some(PanelObservation {
                host: Some(42),
                observed: true,
            })
        },
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(true), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert!(verified.ok);
    assert_eq!(verified.verified, Some(false));
    assert_eq!(verified.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        verified.verification_required.as_deref(),
        Some("accessibility_or_screenshot")
    );
    assert_eq!(
        verified.message.as_deref(),
        Some(
            "open panel is attached to window 42, not requested window 9; re-observe that window before continuing; do not repeat cmd+o"
        )
    );
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_unconfirmed_appends_to_existing_message() {
    // Arrange
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| false,
        observe: &|_window| {
            Some(PanelObservation {
                host: Some(9),
                observed: true,
            })
        },
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(false), Some("existing"), None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(verified.verified, Some(false));
    assert_eq!(
        verified.message.as_deref(),
        Some(
            "existing; open-panel result is unconfirmed; re-observe before continuing; do not repeat cmd+o"
        )
    );
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_unconfirmed_uses_literal_without_message() {
    // Arrange
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &|_window| None,
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(false), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(
        verified.message.as_deref(),
        Some("open-panel result is unconfirmed; re-observe before continuing; do not repeat cmd+o")
    );
}

#[test]
fn test_key_batch_verify_explicit_open_panel_result_verified_without_panel_is_unchanged() {
    // Arrange
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &|_window| None,
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(true), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(verified, result);
}

#[test]
fn test_key_batch_deliver_key_batch_with_sleeps_between_keys() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let sleeps = std::cell::RefCell::new(Vec::new());
    let mut deliver = |_token: &str| ok_batch(Some(false));
    let mut sleep = |duration| sleeps.borrow_mut().push(duration);
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert_eq!(result, batch_delivery_result(&tokens));
    assert_eq!(*sleeps.borrow(), vec![BATCH_INTER_KEY_GAP]);
    assert_eq!(BATCH_INTER_KEY_GAP, Duration::from_millis(40));
}

#[test]
fn test_key_batch_deliver_key_batch_with_verified_result_omits_verification_channel() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let mut deliver = |_token: &str| ok_batch(Some(true));
    let mut sleep = |_duration| {};
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required, None);
    assert_eq!(
        result.message.as_deref(),
        Some("delivered 2 keys in order: a b")
    );
}

#[test]
fn test_key_batch_deliver_key_batch_with_first_failure_reports_key_message() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let sleeps = std::cell::RefCell::new(Vec::new());
    let mut deliver = |_token: &str| failed_batch(Some("nope"));
    let mut sleep = |duration| sleeps.borrow_mut().push(duration);
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("key 1/2 \"a\": nope"));
    assert!(sleeps.borrow().is_empty());
}

#[test]
fn test_key_batch_deliver_key_batch_with_second_failure_prefixes_delivered_count() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let count = std::cell::Cell::new(0_usize);
    let mut deliver = |_token: &str| {
        let next = count.get() + 1;
        count.set(next);
        match next {
            1 => ok_batch(Some(false)),
            _ => failed_batch(None),
        }
    };
    let mut sleep = |_duration| {};
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some(
            "delivered 1/2 keys before failure; earlier keys were not rolled back; key 2/2 \"b\": failed"
        )
    );
}

#[test]
fn test_key_batch_deliver_key_batch_with_sentinel_stops_the_batch() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let count = std::cell::Cell::new(0_usize);
    let mut deliver = |_token: &str| {
        let next = count.get() + 1;
        count.set(next);
        match next {
            1 => ok_batch(Some(false)),
            _ => failed_batch(Some("unverifiable")),
        }
    };
    let mut sleep = |_duration| {};
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("key batch stopped at 2/2; remaining keys were not delivered")
    );
}

#[test]
fn test_key_batch_deliver_key_batch_with_cancel_before_first_key() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let delivered = std::cell::Cell::new(0_usize);
    let mut deliver = |_token: &str| {
        delivered.set(delivered.get() + 1);
        ok_batch(Some(false))
    };
    let mut sleep = |_duration| {};
    let cancelled = || true;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("stopped before key 1/2; no keys were delivered")
    );
    assert_eq!(delivered.get(), 0);
}

#[test]
fn test_key_batch_deliver_key_batch_with_cancel_before_second_key() {
    // Arrange
    let tokens = batch_tokens(&["a", "b"]);
    let cancel_flag = std::cell::Cell::new(false);
    let mut deliver = |_token: &str| {
        cancel_flag.set(true);
        ok_batch(Some(false))
    };
    let mut sleep = |_duration| {};
    let is_cancelled = || cancel_flag.get();
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &is_cancelled,
    };

    // Act
    let result = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("stopped before key 2/2 (1/2 delivered); earlier keys were not rolled back")
    );
}

fn deliver_key_with_reused_callbacks(
    pid: i32,
    token: &str,
    fail_post: bool,
    sleeps: &std::cell::Cell<usize>,
) -> (Result<(), PlatformError>, usize) {
    let posts = std::cell::Cell::new(0_usize);
    let result = deliver_key_with(
        pid,
        &dispatch(token),
        |_pid, _spec| {
            posts.set(posts.get() + 1);
            if fail_post {
                Err(PlatformError::Denied)
            } else {
                Ok(())
            }
        },
        |_duration| sleeps.set(sleeps.get() + 1),
    );
    (result, posts.get())
}

#[test]
fn test_key_batch_normalize_key_dsl_sorts_equal_rank_parts() {
    // Act
    let repeated = normalize_key_dsl("shift+shift");
    let unknown = normalize_key_dsl("foo+bar");

    // Assert
    assert_eq!(repeated, "shift+shift");
    assert_eq!(unknown, "bar+foo");
}

#[test]
fn test_key_batch_parse_key_dsl_plus_only_is_empty_error() {
    // Act
    let result = parse_key_dsl("++");

    // Assert
    assert_eq!(result, Err(KeyDslError::Empty));
}

#[test]
fn test_key_batch_shifted_symbols_map_to_shifted_keycodes() {
    assert_keycodes(&[
        ("!", 18),
        ("@", 19),
        ("#", 20),
        ("$", 21),
        ("%", 23),
        ("^", 22),
        ("&", 26),
        ("*", 28),
        ("(", 25),
        (")", 29),
        ("+", 24),
        ("_", 27),
        ("{", 33),
        ("}", 30),
        ("|", 42),
        (":", 41),
        ("\"", 39),
        ("<", 43),
        (">", 47),
        ("?", 44),
        ("~", 50),
    ]);
}

#[test]
fn test_key_batch_keypad_digit_aliases_map_to_keycodes() {
    assert_keycodes(&[
        ("kp_1", 83),
        ("numpad_1", 83),
        ("kp_2", 84),
        ("kp_3", 85),
        ("kp_4", 86),
        ("kp_5", 87),
        ("kp_6", 88),
    ]);
}

#[test]
fn test_key_batch_event_specs_shifted_symbol_adds_shift_flag() {
    // Arrange
    let spec = KeySpec::parse("!");

    // Act
    let events = key_event_specs(&spec);

    // Assert
    assert_eq!(
        events,
        Ok(vec![
            EventSpec::Key {
                code: 18,
                key_down: true,
                flags: FLAG_SHIFT,
            },
            EventSpec::Key {
                code: 18,
                key_down: false,
                flags: FLAG_SHIFT,
            },
        ])
    );
}

#[test]
fn test_key_batch_menu_shortcut_matches_alt_and_ctrl_modifiers() {
    // Arrange
    let alt = shortcut_attrs(None, Some(31), Some(2));
    let ctrl = shortcut_attrs(None, Some(31), Some(4));
    let wrong_alt = shortcut_attrs(None, Some(31), Some(0));

    // Act
    let alt_match = menu_shortcut_matches(&alt, 31, FLAG_CMD | FLAG_ALT);
    let ctrl_match = menu_shortcut_matches(&ctrl, 31, FLAG_CMD | FLAG_CTRL);
    let alt_mismatch = menu_shortcut_matches(&wrong_alt, 31, FLAG_CMD | FLAG_ALT);

    // Assert
    assert!(alt_match);
    assert!(ctrl_match);
    assert!(!alt_mismatch);
}

#[test]
fn test_key_batch_find_menu_item_with_depth_zero_returns_none() {
    // Act
    let found = super::find_menu_item_with(
        &1_u64,
        0,
        31,
        FLAG_CMD,
        &menu_children,
        &menu_role,
        &menu_shortcut,
    );

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_key_batch_panel_observation_without_host_confirms() {
    // Arrange
    let inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &|_window| {
            Some(PanelObservation {
                host: None,
                observed: true,
            })
        },
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let result = key_result(Some(false), None, None, None, None);

    // Act
    let verified = verify_explicit_open_panel_result(&result, &inputs);

    // Assert
    assert_eq!(verified.verified, Some(true));
    assert_eq!(verified.effect.as_deref(), Some("confirmed"));
}

#[test]
fn test_key_batch_panel_observation_refuses_intervened_absent_or_wrong_window() {
    // Arrange
    let observe = |_window| {
        Some(PanelObservation {
            host: Some(9),
            observed: true,
        })
    };
    let intervened_inputs = PanelVerifyInputs {
        keys: "cmd+o",
        window_id: Some(9),
        panel_was_absent: true,
        baseline_still_matches: &|| true,
        observe: &observe,
        sleep: &|_duration| {},
        log: &|_message| {},
    };
    let not_absent_inputs = PanelVerifyInputs {
        panel_was_absent: false,
        ..PanelVerifyInputs {
            keys: "cmd+o",
            window_id: Some(9),
            panel_was_absent: true,
            baseline_still_matches: &|| true,
            observe: &observe,
            sleep: &|_duration| {},
            log: &|_message| {},
        }
    };
    let intervened = key_result(Some(false), None, Some(true), None, None);
    let other_window = key_result(Some(false), None, None, None, Some(77));

    // Act
    let intervened_result = verify_explicit_open_panel_result(&intervened, &intervened_inputs);
    let not_absent_result = verify_explicit_open_panel_result(
        &key_result(Some(false), None, None, None, None),
        &not_absent_inputs,
    );
    let other_window_result = verify_explicit_open_panel_result(&other_window, &intervened_inputs);

    // Assert
    assert_eq!(intervened_result.verified, Some(false));
    assert_eq!(not_absent_result.verified, Some(false));
    assert_eq!(other_window_result.verified, Some(false));
}

#[test]
fn test_key_batch_verified_select_all_with_missing_initial_range_writes_and_verifies() {
    // Arrange
    let calls = std::cell::Cell::new(0_usize);
    let read_range = |_target: &TextTarget| {
        let call = calls.get();
        calls.set(call + 1);
        (call > 0).then_some((0, 3))
    };
    let backend = super::SelectAllBackend {
        read_value: &|_target| Some("abc".to_owned()),
        read_range: &read_range,
        write_range: &|_target, _location, _length| Ok(()),
    };

    // Act
    let outcome = verified_select_all_with(&TextTarget(4), &backend);

    // Assert
    assert_eq!(outcome, SelectAllOutcome::Verified);
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_key_batch_deliver_key_batch_with_stops_on_unverifiable_errors() {
    // Arrange
    let tokens = batch_tokens(&["a"]);
    let mode = std::cell::Cell::new(0_u8);
    let mut deliver = |_token: &str| match mode.get() {
        0 => failed_batch(Some("unverifiable")),
        _ => failed_batch(Some("pending_editor_write_guard")),
    };
    let mut sleep = |_duration| {};
    let cancelled = || false;
    let mut seams = BatchDeliverySeams {
        deliver: &mut deliver,
        sleep: &mut sleep,
        is_cancelled: &cancelled,
    };

    // Act
    let first = deliver_key_batch_with(&tokens, &mut seams);
    mode.set(1);
    let second = deliver_key_batch_with(&tokens, &mut seams);

    // Assert
    let expected = Some("key batch stopped at 1/1; remaining keys were not delivered");
    assert_eq!(first.error.as_deref(), expected);
    assert_eq!(second.error.as_deref(), expected);
}

#[test]
fn test_key_batch_deliver_key_with_reused_callbacks_covers_paths() {
    // Arrange
    let sleeps = std::cell::Cell::new(0_usize);

    // Act
    let zero = deliver_key_with_reused_callbacks(0, "space", false, &sleeps);
    let unsupported = deliver_key_with_reused_callbacks(TARGET_PID, "f25", false, &sleeps);
    let delivered = deliver_key_with_reused_callbacks(TARGET_PID, "space", false, &sleeps);
    let failed = deliver_key_with_reused_callbacks(TARGET_PID, "space", true, &sleeps);

    // Assert
    assert_eq!(zero, (Err(PlatformError::Denied), 0));
    assert_eq!(unsupported, (Err(PlatformError::Unavailable), 0));
    assert_eq!(delivered, (Ok(()), 2));
    assert_eq!(failed, (Err(PlatformError::Denied), 1));
    assert_eq!(sleeps.get(), 2);
}

#[test]
fn test_key_batch_system_verified_select_all_missing_handle_is_unverified() {
    // Act
    let outcome = super::system_verified_select_all(0, &TextTarget(u64::MAX));

    // Assert
    assert_eq!(outcome, SelectAllOutcome::NotVerified);
}
