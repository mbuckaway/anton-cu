// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for `press_key` tokenisation, routing and batch delivery.

use std::collections::VecDeque;
use std::time::Duration;

use mockall::Sequence;
use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::input::Cancellation;
use crate::input::press_key::{
    INTER_KEY_GAP, KEY_HOLD, KEY_SPACE, KeyDispatch, KeySpec, MockPressKeyHost, Modifiers,
    OPEN_PANEL_SHORTCUT, OpenPanelBaseline, PressKeyControl, PressKeyRequest, SelectAllOutcome,
    TextTarget, batch_delivery_result, press_key, tokenize_keys,
};
use crate::input::verify::unverifiable;
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::press_key::Args;

const TARGET_PID: i32 = 4242;
const BASELINE: OpenPanelBaseline = OpenPanelBaseline(9);
const TARGET: TextTarget = TextTarget(7);

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values: VecDeque<Duration> = values.into();
    move || values.pop_front().unwrap_or(Duration::MAX)
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn request(keys: &str, activate: bool) -> PressKeyRequest {
    PressKeyRequest {
        pid: TARGET_PID,
        keys: keys.to_owned(),
        activate,
        window_id: Some(11),
        screenshot_id: Some("shot-1".to_owned()),
    }
}

fn dispatch(token: &str) -> KeyDispatch {
    KeyDispatch {
        token: token.to_owned(),
        spec: KeySpec::parse(token),
        background: true,
        panel_baseline: Some(BASELINE),
        dispatch_at: None,
    }
}

fn menu_result(message: &str) -> OkResult {
    let mut result = unverifiable();
    result.message = Some(message.to_owned());
    result
}

#[test]
fn test_press_key_tokenize_splits_unicode_whitespace() {
    // Arrange / Act
    let tokens = tokenize_keys("  cmd+c\u{00A0}cmd+v\t\n\u{3000}space  ");

    // Assert
    assert_eq!(tokens, vec!["cmd+c", "cmd+v", "space"]);
}

#[test]
fn test_press_key_tokenize_empty_and_whitespace_only_is_empty() {
    // Arrange / Act
    let empty = tokenize_keys("");
    let whitespace = tokenize_keys(" \t\r\n\u{00A0}");

    // Assert
    assert_eq!(empty, Vec::<String>::new());
    assert_eq!(whitespace, Vec::<String>::new());
}

#[test]
fn test_press_key_tokenize_keeps_zero_width_space_inside_token() {
    // Arrange / Act
    let tokens = tokenize_keys("a\u{200B}b c");

    // Assert
    assert_eq!(tokens, vec!["a\u{200B}b", "c"]);
}

#[test]
fn test_press_key_parse_spec_space_spells_the_space_key() {
    // Arrange / Act
    let lower = KeySpec::parse("space");
    let upper = KeySpec::parse("Space");

    // Assert
    assert_eq!(KEY_SPACE, "space");
    assert_eq!(lower.modifiers, Modifiers::default());
    assert_eq!(lower.key, KEY_SPACE);
    assert_eq!(upper.key, KEY_SPACE);
}

#[test]
fn test_press_key_parse_spec_maps_every_modifier_alias() {
    // Arrange / Act
    let names = KeySpec::parse("cmd+ctrl+alt+shift+x");
    let aliases = KeySpec::parse("command+control+option+meta+opt+y");
    let unknown = KeySpec::parse("super+a");

    // Assert
    assert_eq!(
        names.modifiers,
        Modifiers {
            cmd: true,
            ctrl: true,
            alt: true,
            shift: true,
        }
    );
    assert_eq!(names.key, "x");
    assert_eq!(
        aliases.modifiers,
        Modifiers {
            cmd: true,
            ctrl: true,
            alt: true,
            shift: false,
        }
    );
    assert_eq!(aliases.key, "y");
    assert_eq!(unknown.modifiers, Modifiers::default());
    assert_eq!(unknown.key, "a");
}

#[test]
fn test_press_key_parse_spec_plain_token_has_no_modifiers() {
    // Arrange / Act
    let spec = KeySpec::parse("Tab");

    // Assert
    assert_eq!(spec.modifiers, Modifiers::default());
    assert_eq!(spec.key, "tab");
}

#[test]
fn test_press_key_spec_select_all_accepts_ctrl_a_case_insensitive() {
    // Arrange / Act
    let lower = KeySpec::parse("ctrl+a");
    let upper = KeySpec::parse("control+A");

    // Assert
    assert!(lower.is_select_all());
    assert!(upper.is_select_all());
}

#[test]
fn test_press_key_spec_select_all_rejects_other_chords() {
    // Arrange / Act
    let no_ctrl = KeySpec::parse("a");
    let with_cmd = KeySpec::parse("ctrl+cmd+a");
    let with_alt = KeySpec::parse("ctrl+alt+a");
    let with_shift = KeySpec::parse("ctrl+shift+a");
    let other_key = KeySpec::parse("ctrl+b");

    // Assert
    assert!(!no_ctrl.is_select_all());
    assert!(!with_cmd.is_select_all());
    assert!(!with_alt.is_select_all());
    assert!(!with_shift.is_select_all());
    assert!(!other_key.is_select_all());
}

#[test]
fn test_press_key_request_from_args_maps_fields() {
    // Arrange
    let args = Args {
        activate: Some(true),
        app: Some("Example".to_owned()),
        keys: "cmd+a".to_owned(),
        pid: Some(TARGET_PID),
        screenshot_id: Some("shot-1".to_owned()),
        window_id: Some(11),
    };

    // Act
    let mapped = PressKeyRequest::from_args(TARGET_PID, &args);
    let defaults = PressKeyRequest::from_args(
        TARGET_PID,
        &Args {
            activate: None,
            app: None,
            keys: String::new(),
            pid: None,
            screenshot_id: None,
            window_id: None,
        },
    );

    // Assert
    assert_eq!(
        mapped,
        PressKeyRequest {
            pid: TARGET_PID,
            keys: "cmd+a".to_owned(),
            activate: true,
            window_id: Some(11),
            screenshot_id: Some("shot-1".to_owned()),
        }
    );
    assert!(!defaults.activate);
    assert_eq!(defaults.window_id, None);
    assert_eq!(defaults.screenshot_id, None);
}

#[test]
fn test_press_key_cancelled_before_route_returns_cancelled_without_host_calls() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline().times(0);
    host.expect_menu_command().times(0);
    host.expect_focused_text_target().times(0);
    host.expect_verified_select_all().times(0);
    host.expect_deliver_key().times(0);
    host.expect_raise_app().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("cancelled"));
}

#[test]
fn test_press_key_deadline_before_route_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline().times(0);
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    host.expect_raise_app().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = press_key(&request("a", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("deadline_exceeded"));
}

#[test]
fn test_press_key_single_path_captures_baseline_and_dispatches_space() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app().times(0);
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("space"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(dispatch("space")))
        .times(1)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("space", false), &host, &control);

    // Assert
    assert_eq!(OPEN_PANEL_SHORTCUT, "cmd+o");
    assert_eq!(result, unverifiable());
}

#[test]
fn test_press_key_single_path_activate_true_raises_and_uses_foreground_flag() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = KeyDispatch {
        token: "space".to_owned(),
        spec: KeySpec::parse("space"),
        background: false,
        panel_baseline: Some(BASELINE),
        dispatch_at: None,
    };
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_raise_app()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Ok(()));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("space"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("space", true), &host, &control);

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_press_key_single_path_raise_failure_returns_platform_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_raise_app()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Err(PlatformError::Denied));
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("space", true), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_press_key_single_path_cancel_during_baseline_posts_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_from_host = cancel.clone();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(move |_| {
            cancel_from_host.cancel();
            BASELINE
        });
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("space", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("cancelled"));
}

#[test]
fn test_press_key_single_path_menu_command_is_pressed_as_menu_item() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let menu = menu_result("menu");
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app().times(0);
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("cmd+o"))
        .times(1)
        .return_const(Some(menu.clone()));
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("cmd+o", false), &host, &control);

    // Assert
    assert_eq!(result, menu);
}

#[test]
fn test_press_key_single_path_ctrl_a_with_focus_uses_verified_select_all() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(TARGET));
    host.expect_verified_select_all()
        .with(eq(TARGET_PID), eq(TARGET))
        .times(1)
        .return_const(SelectAllOutcome::Verified);
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("ctrl+a", false), &host, &control);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.error, None);
}

#[test]
fn test_press_key_single_path_ctrl_a_unverified_select_all_returns_unverifiable() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(TARGET));
    host.expect_verified_select_all()
        .with(eq(TARGET_PID), eq(TARGET))
        .times(1)
        .return_const(SelectAllOutcome::NotVerified);
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("ctrl+a", false), &host, &control);

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_press_key_single_path_ctrl_a_without_focus_posts_the_chord() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = KeyDispatch {
        token: "ctrl+a".to_owned(),
        spec: KeySpec::parse("ctrl+a"),
        background: true,
        panel_baseline: Some(BASELINE),
        dispatch_at: None,
    };
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    host.expect_verified_select_all().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("ctrl+a"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("ctrl+a", false), &host, &control);

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_press_key_single_path_deliver_error_returns_platform_text() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(dispatch("a")))
        .times(1)
        .returning(|_, _| Err(PlatformError::Unavailable));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_press_key_batch_preserves_order_with_dispatch_timestamps() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(clock_sequence(vec![
        Duration::from_millis(100),
        Duration::from_millis(200),
    ]));
    let first = KeyDispatch {
        token: "a".to_owned(),
        spec: KeySpec::parse("a"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(100)),
    };
    let second = KeyDispatch {
        token: "space".to_owned(),
        spec: KeySpec::parse("space"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(200)),
    };
    let mut sequence = Sequence::new();
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app().times(0);
    host.expect_capture_open_panel_baseline().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(first))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("space"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(second))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a space", false), &host, &control);

    // Assert
    assert_eq!(
        result,
        batch_delivery_result(&["a".to_owned(), "space".to_owned()])
    );
    assert_eq!(
        result.message.as_deref(),
        Some("delivered 2 keys in order: a space")
    );
}

#[test]
fn test_press_key_batch_activate_true_raises_once() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(clock_sequence(vec![
        Duration::from_millis(1),
        Duration::from_millis(2),
    ]));
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Ok(()));
    host.expect_menu_command().times(2).returning(|_, _| None);
    host.expect_deliver_key().times(2).returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a b", true), &host, &control);

    // Assert
    assert_eq!(
        result,
        batch_delivery_result(&["a".to_owned(), "b".to_owned()])
    );
}

#[test]
fn test_press_key_batch_raise_failure_returns_platform_error_without_posts() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    host.expect_menu_command().times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a b", true), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_press_key_batch_cancellation_stops_without_further_posts() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_from_host = cancel.clone();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(50));
    let mut sequence = Sequence::new();
    let mut host = MockPressKeyHost::new();
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    let expected = KeyDispatch {
        token: "a".to_owned(),
        spec: KeySpec::parse("a"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(50)),
    };
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(move |_, _| {
            cancel_from_host.cancel();
            Ok(())
        });
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(0);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(dispatch("b")))
        .times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a b", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("cancelled"));
}

#[test]
fn test_press_key_batch_deadline_stops_between_tokens() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(4).returning(clock_sequence(vec![
        Duration::from_secs(1),
        Duration::from_secs(1),
        Duration::from_secs(5),
        Duration::from_secs(10),
    ]));
    let first = KeyDispatch {
        token: "a".to_owned(),
        spec: KeySpec::parse("a"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_secs(5)),
    };
    let mut host = MockPressKeyHost::new();
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(first))
        .times(1)
        .returning(|_, _| Ok(()));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = press_key(&request("a b", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("deadline_exceeded"));
}

#[test]
fn test_press_key_batch_routes_menu_item_select_all_and_raw_in_order() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::from_millis(10),
        Duration::from_millis(20),
        Duration::from_millis(30),
    ]));
    let menu = menu_result("menu");
    let expected = KeyDispatch {
        token: "b".to_owned(),
        spec: KeySpec::parse("b"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(10)),
    };
    let mut sequence = Sequence::new();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("cmd+c"))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(menu));
    host.expect_focused_text_target()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(TARGET));
    host.expect_verified_select_all()
        .with(eq(TARGET_PID), eq(TARGET))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(SelectAllOutcome::Verified);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("ctrl+a"))
        .times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("b cmd+c ctrl+a", false), &host, &control);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
}

#[test]
fn test_press_key_batch_menu_failure_short_circuits_remaining_tokens() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(1));
    let mut failure = unverifiable();
    failure.ok = false;
    failure.error = Some("menu failed".to_owned());
    let mut host = MockPressKeyHost::new();
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("cmd+c"))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(0);
    host.expect_deliver_key().times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("cmd+c b", false), &host, &control);

    // Assert
    assert_eq!(result, failure);
}

#[test]
fn test_press_key_batch_deliver_error_stops_the_batch() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(1));
    let mut host = MockPressKeyHost::new();
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .returning(|_, _| None);
    let expected = KeyDispatch {
        token: "a".to_owned(),
        spec: KeySpec::parse("a"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(1)),
    };
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .returning(|_, _| Err(PlatformError::TimedOut));
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(0);
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("a b", false), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
}

#[test]
fn test_press_key_single_empty_keys_reaches_single_path() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = KeyDispatch {
        token: "   ".to_owned(),
        spec: KeySpec::parse("   "),
        background: true,
        panel_baseline: Some(BASELINE),
        dispatch_at: None,
    };
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(BASELINE);
    host.expect_focused_text_target().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("   "))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected))
        .times(1)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = press_key(&request("   ", false), &host, &control);

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_press_key_timing_constants_match_the_u30_fixture_policy() {
    // Arrange / Act / Assert
    assert_eq!(KEY_HOLD, Duration::from_millis(100));
    assert_eq!(INTER_KEY_GAP, Duration::from_millis(70));
}

#[test]
fn test_press_key_batch_delivery_result_matches_the_u30_fixture_shape() {
    // Arrange
    let tokens = vec![
        "a".to_owned(),
        "b".to_owned(),
        "c".to_owned(),
        "d".to_owned(),
    ];

    // Act
    let result = batch_delivery_result(&tokens);

    // Assert
    assert!(result.ok);
    assert_eq!(result.error, None);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(
        result.message.as_deref(),
        Some("delivered 4 keys in order: a b c d")
    );
    assert_eq!(result.effect, None);
    assert_eq!(result.used_backend, None);
    assert_eq!(result.error_code, None);
    assert_eq!(result.recovery, None);
    assert_eq!(result.ax_error, None);
    assert_eq!(result.editor_write_diagnosis, None);
    assert_eq!(result.selected_text, None);
    assert_eq!(result.occluded, None);
    assert_eq!(result.foreground_changed, None);
    assert_eq!(result.user_intervened, None);
    assert_eq!(result.window_id, None);
    assert_eq!(result.window_ready, None);
    assert_eq!(result.reused_existing, None);
}

#[test]
fn test_press_key_batch_delivery_result_empty_tokens_reports_zero() {
    // Arrange / Act
    let result = batch_delivery_result(&[]);

    // Assert
    assert!(result.ok);
    assert_eq!(
        result.message.as_deref(),
        Some("delivered 0 keys in order: ")
    );
}
