// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `paste` orchestration (RE4 RT43).

use std::time::Duration;

use mockall::Sequence;
use mockall::predicate::eq;

use crate::clock::{Clock, MockClock};
use crate::input::Cancellation;
use crate::input::paste::{
    ALLOWED_FORMATS, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_EMPTY_PASTE,
    ERROR_FOCUS_NOT_OWNED, ERROR_FOCUS_PREP_UNBOUND, ERROR_LIVE_FOCUS_UNAVAILABLE,
    ERROR_NO_WINDOW_FOR_PID, ERROR_SNAPSHOT_CHANGED, ElementHandle, FORMAT_ERROR_PREFIX,
    FORMAT_ERROR_SUFFIX, FORMAT_HTML, FORMAT_MD, FORMAT_TEXT, MAX_WEB_AREA_DEPTH,
    MESSAGE_UNOBSERVED, MockPasteHost, PasteControl, PasteRequest, PasteSnapshot, PasteTarget,
    PendingPasteOperation, PreparedPaste, TextRange, USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE,
    VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, WEB_AREA_ROLE, WindowInfo, focus_owned_by_window,
    format_name, format_unsupported, normalize_format, paste, paste_target, resolve_window,
    unobserved_delivery,
};
use crate::input::verify::unverifiable;
use crate::result::OkResult;
use crate::tools::paste::{Args, Format};

const TARGET_PID: i32 = 4242;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(77);

const WINDOW: WindowInfo = WindowInfo {
    window_id: WINDOW_ID,
    pid: TARGET_PID,
};
const TARGET: PasteTarget = PasteTarget {
    pid: TARGET_PID,
    window_id: WINDOW_ID,
};
const RANGE: TextRange = TextRange {
    location: 1,
    length: 2,
};

fn request(format: &str) -> PasteRequest {
    PasteRequest {
        pid: TARGET_PID,
        app: None,
        format: format.to_owned(),
        screenshot_id: None,
        text: "hello".to_owned(),
        window_id: None,
    }
}

fn control<'a>(cancel: &'a Cancellation, clock: &'a dyn Clock) -> PasteControl<'a> {
    PasteControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn keyboard_window(host: &mut MockPasteHost) {
    host.expect_explicit_action_window().times(0);
    host.expect_explicit_keyboard_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_preferred_window_from_list().times(0);
    host.expect_resolve_window().times(0);
}

fn guard_none(host: &mut MockPasteHost, format: &str) {
    host.expect_pending_editor_write_guard()
        .with(
            eq(TARGET),
            eq(PendingPasteOperation {
                format: format.to_owned(),
                text: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| None);
}

fn snapshot_reads(host: &mut MockPasteHost, times: usize) {
    host.expect_string_value()
        .with(eq(ELEMENT))
        .times(times)
        .return_const(Some("before".to_owned()));
    host.expect_selected_text_range()
        .with(eq(ELEMENT))
        .times(times)
        .return_const(Some(RANGE));
}

fn marker() -> OkResult {
    let mut result = unverifiable();
    result.message = Some("delivered".to_owned());
    result
}

#[test]
fn test_paste_constants_match_recovered_values() {
    // Arrange / Act / Assert
    assert_eq!(FORMAT_TEXT, "text");
    assert_eq!(FORMAT_MD, "md");
    assert_eq!(FORMAT_HTML, "html");
    assert_eq!(ALLOWED_FORMATS, ["text", "md", "html"]);
    assert_eq!(FORMAT_ERROR_PREFIX, "paste format ");
    assert_eq!(
        FORMAT_ERROR_SUFFIX,
        " is unsupported; use text, md, or html"
    );
    assert_eq!(FORMAT_ERROR_SUFFIX.len(), 38);
    assert_eq!(
        format_unsupported("rtf"),
        "paste format rtf is unsupported; use text, md, or html"
    );
    assert_eq!(ERROR_NO_WINDOW_FOR_PID, "no window for pid");
    assert_eq!(ERROR_NO_WINDOW_FOR_PID.len(), 17);
    assert_eq!(
        ERROR_FOCUS_NOT_OWNED,
        "text focus does not belong to the target window; no input delivered"
    );
    assert_eq!(ERROR_FOCUS_NOT_OWNED.len(), 67);
    assert_eq!(
        ERROR_FOCUS_PREP_UNBOUND,
        "observe or explicitly select the input window before preparing text focus; no paste attempted"
    );
    assert_eq!(ERROR_FOCUS_PREP_UNBOUND.len(), 93);
    assert_eq!(
        ERROR_LIVE_FOCUS_UNAVAILABLE,
        "live text focus is unavailable in the target window; no paste attempted"
    );
    assert_eq!(ERROR_LIVE_FOCUS_UNAVAILABLE.len(), 71);
    assert_eq!(
        ERROR_SNAPSHOT_CHANGED,
        "background preparation changed the text target or selection; no paste attempted"
    );
    assert_eq!(ERROR_SNAPSHOT_CHANGED.len(), 79);
    assert_eq!(ERROR_EMPTY_PASTE, "empty paste; no input attempted");
    assert_eq!(ERROR_CANCELLED, "cancelled");
    assert_eq!(ERROR_DEADLINE_EXCEEDED, "deadline_exceeded");
    assert_eq!(WEB_AREA_ROLE, "AXWebArea");
    assert_eq!(MAX_WEB_AREA_DEPTH, 64);
    assert_eq!(
        VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
        "accessibility_or_screenshot"
    );
    assert_eq!(
        USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE,
        "background_clipboard_paste"
    );
    assert_eq!(
        MESSAGE_UNOBSERVED,
        "paste completion was not observed; temporary clipboard retained; observe before continuing"
    );
}

#[test]
fn test_paste_unobserved_delivery_matches_fixture_fields() {
    // Arrange / Act
    let result = unobserved_delivery(1064);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_UNOBSERVED));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE)
    );
    assert_eq!(result.window_id, Some(1064));
    assert_eq!(result.error_code, None);
    assert_eq!(result.recovery, None);
    assert_eq!(result.ax_error, None);
    assert_eq!(result.error, None);
    assert_eq!(result.editor_write_diagnosis, None);
    assert_eq!(result.selected_text, None);
    assert_eq!(result.occluded, None);
    assert_eq!(result.foreground_changed, None);
    assert_eq!(result.user_intervened, None);
    assert_eq!(result.window_ready, None);
    assert_eq!(result.reused_existing, None);
}

#[test]
fn test_paste_unobserved_delivery_serializes_fixture_value_subset() {
    // Arrange / Act
    let value = serde_json::to_value(unobserved_delivery(1064)).unwrap_or_default();

    // Assert
    assert_eq!(
        value,
        serde_json::json!({
            "ok": true,
            "verified": false,
            "verification_required": "accessibility_or_screenshot",
            "effect": "unverifiable",
            "message": "paste completion was not observed; temporary clipboard retained; observe before continuing",
            "used_backend": "background_clipboard_paste",
            "window_id": 1064,
        })
    );
}

#[test]
fn test_paste_normalize_format_empty_defaults_to_text() {
    // Arrange / Act
    let result = normalize_format("");

    // Assert
    assert_eq!(result, Ok("text".to_owned()));
}

#[test]
fn test_paste_normalize_format_lowercases_accepted_formats() {
    // Arrange / Act
    let text = normalize_format("TEXT");
    let md = normalize_format("Md");
    let html = normalize_format("HTML");

    // Assert
    assert_eq!(text, Ok("text".to_owned()));
    assert_eq!(md, Ok("md".to_owned()));
    assert_eq!(html, Ok("html".to_owned()));
}

#[test]
fn test_paste_normalize_format_rejects_unsupported_with_lowercased_message() {
    // Arrange / Act
    let result = normalize_format("RTF");

    // Assert
    assert_eq!(
        result,
        Err("paste format rtf is unsupported; use text, md, or html".to_owned())
    );
}

#[test]
fn test_paste_format_name_maps_every_variant() {
    // Arrange / Act / Assert
    assert_eq!(format_name(Format::Text), "text");
    assert_eq!(format_name(Format::Md), "md");
    assert_eq!(format_name(Format::Html), "html");
}

#[test]
fn test_paste_request_from_args_maps_every_field() {
    // Arrange
    let args = Args {
        app: Some("Example".to_owned()),
        format: Format::Html,
        pid: Some(TARGET_PID),
        screenshot_id: Some("shot-1".to_owned()),
        text: "hello".to_owned(),
        window_id: Some(WINDOW_ID),
    };

    // Act
    let mapped = PasteRequest::from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(
        mapped,
        PasteRequest {
            pid: TARGET_PID,
            app: Some("Example".to_owned()),
            format: "html".to_owned(),
            screenshot_id: Some("shot-1".to_owned()),
            text: "hello".to_owned(),
            window_id: Some(WINDOW_ID),
        }
    );
}

#[test]
fn test_paste_focus_owned_by_window_predicate() {
    // Arrange / Act / Assert
    assert!(focus_owned_by_window(None, WINDOW_ID));
    assert!(focus_owned_by_window(Some(WINDOW_ID), WINDOW_ID));
    assert!(!focus_owned_by_window(Some(7), WINDOW_ID));
}

#[test]
fn test_paste_window_precedence_explicit_wins() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_action_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_explicit_keyboard_window().times(0);
    host.expect_preferred_window_from_list().times(0);
    host.expect_resolve_window().times(0);

    // Act
    let result = resolve_window(TARGET_PID, Some(WINDOW_ID), &host);

    // Assert
    assert_eq!(result, Some(WINDOW));
}

#[test]
fn test_paste_window_precedence_explicit_miss_falls_to_keyboard() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_action_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID))
        .times(1)
        .return_const(None);
    host.expect_explicit_keyboard_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_preferred_window_from_list().times(0);
    host.expect_resolve_window().times(0);

    // Act
    let result = resolve_window(TARGET_PID, Some(WINDOW_ID), &host);

    // Assert
    assert_eq!(result, Some(WINDOW));
}

#[test]
fn test_paste_window_precedence_keyboard_wins_without_explicit() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_action_window().times(0);
    host.expect_explicit_keyboard_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_preferred_window_from_list().times(0);
    host.expect_resolve_window().times(0);

    // Act
    let result = resolve_window(TARGET_PID, None, &host);

    // Assert
    assert_eq!(result, Some(WINDOW));
}

#[test]
fn test_paste_window_precedence_list_and_preferred() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_keyboard_window()
        .times(1)
        .return_const(None);
    host.expect_preferred_window_from_list()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_resolve_window().times(0);

    // Act
    let result = resolve_window(TARGET_PID, None, &host);

    // Assert
    assert_eq!(result, Some(WINDOW));
}

#[test]
fn test_paste_window_precedence_resolve_last() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_keyboard_window()
        .times(1)
        .return_const(None);
    host.expect_preferred_window_from_list()
        .times(1)
        .return_const(None);
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(WINDOW));

    // Act
    let result = resolve_window(TARGET_PID, None, &host);

    // Assert
    assert_eq!(result, Some(WINDOW));
}

#[test]
fn test_paste_window_precedence_none_returns_none() {
    // Arrange
    let mut host = MockPasteHost::new();
    host.expect_explicit_keyboard_window()
        .times(1)
        .return_const(None);
    host.expect_preferred_window_from_list()
        .times(1)
        .return_const(None);
    host.expect_resolve_window().times(1).return_const(None);

    // Act
    let result = resolve_window(TARGET_PID, None, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_paste_target_uses_window_pid_when_positive() {
    // Arrange
    let window = WindowInfo {
        window_id: WINDOW_ID,
        pid: 77,
    };

    // Act
    let target = paste_target(TARGET_PID, window);

    // Assert
    assert_eq!(
        target,
        PasteTarget {
            pid: 77,
            window_id: WINDOW_ID,
        }
    );
}

#[test]
fn test_paste_target_falls_back_to_gate_pid_when_window_pid_non_positive() {
    // Arrange
    let zero = WindowInfo {
        window_id: WINDOW_ID,
        pid: 0,
    };
    let negative = WindowInfo {
        window_id: WINDOW_ID,
        pid: -1,
    };

    // Act
    let from_zero = paste_target(TARGET_PID, zero);
    let from_negative = paste_target(TARGET_PID, negative);

    // Assert
    assert_eq!(
        from_zero,
        PasteTarget {
            pid: TARGET_PID,
            window_id: WINDOW_ID,
        }
    );
    assert_eq!(from_negative, from_zero);
}

#[test]
fn test_paste_invalid_format_returns_exact_error_without_host_calls() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let host = MockPasteHost::new();

    // Act
    let result = paste(&request("RTF"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("paste format rtf is unsupported; use text, md, or html")
    );
    assert_eq!(result.message, None);
}

#[test]
fn test_paste_cancelled_before_work_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let host = MockPasteHost::new();

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_paste_deadline_before_work_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(5));
    let deadline_control = PasteControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_millis(5)),
    };
    let host = MockPasteHost::new();

    // Act
    let result = paste(&request("text"), &host, &deadline_control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_paste_no_window_returns_exact_refusal() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    host.expect_explicit_keyboard_window()
        .times(1)
        .return_const(None);
    host.expect_preferred_window_from_list()
        .times(1)
        .return_const(None);
    host.expect_resolve_window().times(1).return_const(None);
    host.expect_pending_editor_write_guard().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NO_WINDOW_FOR_PID));
}

#[test]
fn test_paste_pending_guard_veto_returns_its_result_verbatim() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let veto = marker();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    host.expect_pending_editor_write_guard()
        .with(
            eq(TARGET),
            eq(PendingPasteOperation {
                format: "text".to_owned(),
                text: "hello".to_owned(),
            }),
        )
        .times(1)
        .return_const(Some(veto.clone()));
    host.expect_focused_text_element().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, veto);
}

#[test]
fn test_paste_focus_preparation_unbound_returns_exact_refusal() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    host.expect_focused_native_text_element()
        .with(eq(TARGET))
        .times(1)
        .return_const(None);
    host.expect_preparation_is_bound()
        .with(eq(TARGET))
        .times(1)
        .return_const(false);
    host.expect_preserve_inactive_text_focus().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_FOCUS_PREP_UNBOUND));
}

#[test]
fn test_paste_preserve_focus_failure_returns_its_result_verbatim() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let failure = marker();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(1)
        .return_const(None);
    host.expect_focused_native_text_element()
        .times(1)
        .return_const(None);
    host.expect_preparation_is_bound()
        .with(eq(TARGET))
        .times(1)
        .return_const(true);
    host.expect_preserve_inactive_text_focus()
        .with(eq(TARGET))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_begin_activation().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, failure);
}

#[test]
fn test_paste_cross_window_focus_refuses_without_activation() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(7));
    host.expect_begin_activation().times(0);
    host.expect_string_value().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_FOCUS_NOT_OWNED));
}

#[test]
fn test_paste_normalizes_format_before_guard_and_delivery() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "md");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 2);
    host.expect_begin_activation()
        .with(eq(crate::input::paste::Activation {
            pid: TARGET_PID,
            window_id: WINDOW_ID,
        }))
        .times(1)
        .return_const(true);
    host.expect_web_area_ancestor()
        .with(eq(ELEMENT), eq(MAX_WEB_AREA_DEPTH))
        .times(1)
        .return_const(false);
    host.expect_complete_renderer_preparation().times(0);
    host.expect_element_equal()
        .with(eq(ELEMENT), eq(ELEMENT))
        .times(1)
        .return_const(true);
    host.expect_app_terminated()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    let delivered = marker();
    host.expect_run_prepared_paste()
        .with(
            eq(TARGET),
            eq(PreparedPaste {
                format: "md".to_owned(),
                text: "hello".to_owned(),
                element: Some(ELEMENT),
            }),
        )
        .times(1)
        .return_const(delivered.clone());
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("MD"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, delivered);
}

#[test]
fn test_paste_snapshot_element_identity_mismatch_refuses() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal()
        .with(eq(ELEMENT), eq(ELEMENT))
        .times(1)
        .return_const(false);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation()
        .with(
            eq(crate::input::paste::Activation {
                pid: TARGET_PID,
                window_id: WINDOW_ID,
            }),
            eq(true),
        )
        .times(1)
        .return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SNAPSHOT_CHANGED));
}

#[test]
fn test_paste_snapshot_value_mismatch_refuses() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    let mut seq = Sequence::new();
    host.expect_string_value()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some("before".to_owned()));
    host.expect_selected_text_range()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(RANGE));
    host.expect_string_value()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some("after".to_owned()));
    host.expect_selected_text_range()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(RANGE));
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SNAPSHOT_CHANGED));
}

#[test]
fn test_paste_snapshot_selection_mismatch_refuses() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    host.expect_string_value()
        .with(eq(ELEMENT))
        .times(2)
        .return_const(Some("before".to_owned()));
    let mut seq = Sequence::new();
    host.expect_selected_text_range()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(RANGE));
    host.expect_selected_text_range()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(TextRange {
            location: 0,
            length: 0,
        }));
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SNAPSHOT_CHANGED));
}

#[test]
fn test_paste_prepared_focus_skips_snapshot_equality_and_delivers() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    host.expect_focused_native_text_element()
        .with(eq(TARGET))
        .times(1)
        .return_const(None);
    host.expect_preparation_is_bound()
        .with(eq(TARGET))
        .times(1)
        .return_const(true);
    host.expect_preserve_inactive_text_focus()
        .with(eq(TARGET))
        .times(1)
        .returning(|_| None);
    let mut seq = Sequence::new();
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_string_value().times(0);
    host.expect_selected_text_range().times(0);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(WINDOW_ID));
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(0);
    let delivered = marker();
    host.expect_run_prepared_paste()
        .times(1)
        .return_const(delivered.clone());
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, delivered);
}

#[test]
fn test_paste_prepared_focus_without_element_refuses_after_activation() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(3)
        .return_const(None);
    host.expect_focused_native_text_element()
        .times(3)
        .return_const(None);
    host.expect_preparation_is_bound()
        .times(1)
        .return_const(true);
    host.expect_preserve_inactive_text_focus()
        .times(1)
        .returning(|_| None);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(0);
    host.expect_complete_renderer_preparation().times(0);
    host.expect_host_window_id().times(0);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_revalidation_refuses_when_host_window_changes() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    let mut seq = Sequence::new();
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(7));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(0);
    host.expect_frontmost_pid().times(0);
    host.expect_element_equal().times(0);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_revalidation_refuses_when_focus_disappears() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    let mut seq = Sequence::new();
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_focused_native_text_element()
        .with(eq(TARGET))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_app_terminated().times(0);
    host.expect_frontmost_pid().times(0);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_revalidation_refuses_when_app_terminated() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(true);
    host.expect_frontmost_pid().times(0);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_revalidation_refuses_when_not_frontmost() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid().times(1).return_const(Some(7));
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_revalidation_refuses_when_frontmost_missing() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid().times(1).return_const(None);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_web_area_ancestor_triggers_renderer_preparation() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 2);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor()
        .with(eq(ELEMENT), eq(64))
        .times(1)
        .return_const(true);
    host.expect_complete_renderer_preparation()
        .with(eq(TARGET))
        .times(1)
        .return_const(());
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste()
        .times(1)
        .return_const(marker());
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.message.as_deref(), Some("delivered"));
}

#[test]
fn test_paste_renderer_preparation_skipped_without_web_area_ancestor() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 2);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor()
        .with(eq(ELEMENT), eq(64))
        .times(1)
        .return_const(false);
    host.expect_complete_renderer_preparation().times(0);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste()
        .times(1)
        .return_const(marker());
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
}

#[test]
fn test_paste_renderer_preparation_skipped_when_activation_false() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 2);
    host.expect_begin_activation().times(1).return_const(false);
    host.expect_web_area_ancestor().times(0);
    host.expect_complete_renderer_preparation().times(0);
    host.expect_app_terminated().times(1).return_const(false);
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste()
        .times(1)
        .return_const(marker());
    host.expect_end_activation()
        .with(
            eq(crate::input::paste::Activation {
                pid: TARGET_PID,
                window_id: WINDOW_ID,
            }),
            eq(false),
        )
        .times(1)
        .return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
}

#[test]
fn test_paste_cancelled_before_delivery_ends_activation() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let cancel_in_callback = cancel.clone();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .times(2)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 2);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_app_terminated().times(1).returning(move |_| {
        cancel_in_callback.cancel();
        false
    });
    host.expect_frontmost_pid()
        .times(1)
        .return_const(Some(TARGET_PID));
    host.expect_element_equal().times(1).return_const(true);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_paste_snapshot_struct_equality() {
    // Arrange
    let first = PasteSnapshot {
        value: Some("a".to_owned()),
        selection: Some(RANGE),
    };
    let second = first.clone();

    // Act / Assert
    assert_eq!(first, second);
}

#[test]
fn test_paste_revalidation_refuses_when_host_window_missing() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .times(2)
        .return_const(Some(ELEMENT));
    let mut seq = Sequence::new();
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(1).return_const(true);
    host.expect_web_area_ancestor().times(1).return_const(false);
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_app_terminated().times(0);
    host.expect_run_prepared_paste().times(0);
    host.expect_end_activation().times(1).return_const(());

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));
}

#[test]
fn test_paste_cancel_during_focus_preparation_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(move |_| {
            flag.cancel();
            Some(ELEMENT)
        });
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation().times(0);
    host.expect_end_activation().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_paste_prepared_focus_ownership_refusal_returns_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    let mut seq = Sequence::new();
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_focused_native_text_element()
        .with(eq(TARGET))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(None);
    host.expect_preparation_is_bound()
        .with(eq(TARGET))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(true);
    host.expect_preserve_inactive_text_focus()
        .with(eq(TARGET))
        .times(1)
        .in_sequence(&mut seq)
        .returning(|_| None);
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut seq)
        .return_const(Some(7));
    host.expect_begin_activation().times(0);
    host.expect_string_value().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_FOCUS_NOT_OWNED));
}

#[test]
fn test_paste_cancel_during_begin_activation_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockPasteHost::new();
    keyboard_window(&mut host);
    guard_none(&mut host, "text");
    host.expect_focused_text_element()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_host_window_id()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(WINDOW_ID));
    snapshot_reads(&mut host, 1);
    host.expect_begin_activation()
        .with(eq(crate::input::paste::Activation {
            pid: TARGET_PID,
            window_id: WINDOW_ID,
        }))
        .times(1)
        .returning(move |_| {
            flag.cancel();
            true
        });
    host.expect_end_activation().times(1).return_const(());
    host.expect_web_area_ancestor().times(0);
    host.expect_run_prepared_paste().times(0);

    // Act
    let result = paste(&request("text"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}
