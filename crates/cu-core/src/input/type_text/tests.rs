// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `type_text` pre-read, write, verify ladder and result
//! fields (RE4 RT38).

use std::time::Duration;

use mockall::predicate::eq;
use serde_json::json;

use crate::clock::{Clock, MockClock};
use crate::input::Cancellation;
use crate::input::type_text::{
    AX_TEXT_AREA_ROLE, AxRedelivery, AxRedeliveryRequest, EFFECT_CONTENT_MISMATCH,
    EFFECT_FOREGROUND_TARGETED, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, FieldSnapshot,
    MESSAGE_AX_RECOVERY_FAILED, MESSAGE_AX_REDELIVERY_FAILED, MESSAGE_DELIVERED_VERIFIED,
    MESSAGE_POSTCONDITION_UNVERIFIED, MESSAGE_REDELIVERED_MISMATCH, MESSAGE_RENDERER_NEEDS_EDITING,
    MESSAGE_SUBMIT_SKIPPED_NO_EDITOR, MockTypeTextHost, REDELIVERY_DELAY, STATUS_DID_NOT_VERIFY,
    SUFFIX_SUBMIT_SKIPPED_REOBSERVE, SubmitOutcome, TextRange, TypeTextControl, TypeTextRequest,
    TypeTextTarget, USED_BACKEND_AX_INSERT, USED_BACKEND_SCREENSHOT, UsedBackend, VerifyStage,
    WriteInput, WriteOutcome, content_already_present, first_normalized_difference, normalize_text,
    single_line_unduplicated, type_text, verify_field, verify_observed,
};
use crate::platform::PlatformError;
use crate::tools::type_text::Args;

const PID: i32 = 42;
const INDEX: i64 = 3;
const WINDOW_ID: u32 = 7;

fn target() -> TypeTextTarget {
    TypeTextTarget {
        index: INDEX,
        window_id: Some(WINDOW_ID),
    }
}

fn indexed_request(text: &str) -> TypeTextRequest {
    TypeTextRequest {
        pid: PID,
        text: text.to_owned(),
        index: Some(INDEX),
        window_id: Some(WINDOW_ID),
        submit: false,
        clear: false,
        activate: false,
        x: None,
        y: None,
    }
}

fn coordinate_request(text: &str, submit: bool) -> TypeTextRequest {
    TypeTextRequest {
        pid: PID,
        text: text.to_owned(),
        index: None,
        window_id: None,
        submit,
        clear: false,
        activate: false,
        x: Some(10.0),
        y: Some(20.0),
    }
}

fn field(value: &str, role: &str) -> FieldSnapshot {
    FieldSnapshot {
        value: Some(value.to_owned()),
        selection: None,
        role: Some(role.to_owned()),
        placeholder: None,
    }
}

fn with_placeholder(value: &str, role: &str, placeholder: &str) -> FieldSnapshot {
    FieldSnapshot {
        value: Some(value.to_owned()),
        selection: None,
        role: Some(role.to_owned()),
        placeholder: Some(placeholder.to_owned()),
    }
}

fn control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn Clock,
    deadline: Option<Duration>,
) -> TypeTextControl<'a> {
    TypeTextControl {
        cancel,
        clock,
        deadline,
    }
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn front_values(values: Vec<Option<i32>>) -> impl FnMut() -> Option<i32> {
    let mut values = values.into_iter();
    move || values.next().flatten()
}

fn read_values(values: Vec<FieldSnapshot>) -> impl FnMut(i32, &TypeTextTarget) -> FieldSnapshot {
    let mut values = values.into_iter();
    move |_, _| values.next().unwrap_or_default()
}

fn write_input_for(
    request: &TypeTextRequest,
    pre_read: &FieldSnapshot,
    present: bool,
) -> WriteInput {
    WriteInput {
        request: request.clone(),
        pre_read: pre_read.clone(),
        content_already_present: present,
    }
}

#[test]
fn test_type_text_normalize_text_canonicalizes_line_endings_and_nbsp() {
    // Arrange
    let raw = "a\r\nb\rc\u{00A0}d";

    // Act
    let normalized = normalize_text(raw);

    // Assert
    assert_eq!(normalized, "a\nb\nc d");
    assert_eq!(normalize_text("plain"), "plain");
}

#[test]
fn test_type_text_verify_observed_matches_raw() {
    // Arrange / Act
    let stage = verify_observed("hello", "hello", None);

    // Assert
    assert_eq!(stage, Some(VerifyStage::Raw));
}

#[test]
fn test_type_text_verify_observed_matches_normalized() {
    // Arrange / Act
    let stage = verify_observed("a\r\nb", "a\nb", None);

    // Assert
    assert_eq!(stage, Some(VerifyStage::Normalized));
}

#[test]
fn test_type_text_verify_observed_strips_placeholder_prefix() {
    // Arrange / Act
    let stage = verify_observed("Search hello", "hello", Some("Search "));

    // Assert
    assert_eq!(stage, Some(VerifyStage::PlaceholderPrefixStripped));
}

#[test]
fn test_type_text_verify_observed_rejects_placeholder_mismatch() {
    // Arrange / Act
    let stage = verify_observed("Search other", "hello", Some("Search "));

    // Assert
    assert_eq!(stage, None);
}

#[test]
fn test_type_text_verify_observed_rejects_mismatch_without_placeholder() {
    // Arrange / Act
    let stage = verify_observed("other", "hello", None);

    // Assert
    assert_eq!(stage, None);
}

#[test]
fn test_type_text_verify_observed_ignores_empty_placeholder() {
    // Arrange / Act
    let stage = verify_observed("hello!", "hello", Some(""));

    // Assert
    assert_eq!(stage, None);
}

#[test]
fn test_type_text_verify_field_requires_a_value() {
    // Arrange
    let snapshot = FieldSnapshot::default();

    // Act
    let stage = verify_field(&snapshot, "hello");

    // Assert
    assert_eq!(stage, None);
}

#[test]
fn test_type_text_verify_field_uses_snapshot_placeholder() {
    // Arrange
    let snapshot = with_placeholder("Search hello", AX_TEXT_AREA_ROLE, "Search ");

    // Act
    let stage = verify_field(&snapshot, "hello");

    // Assert
    assert_eq!(stage, Some(VerifyStage::PlaceholderPrefixStripped));
}

#[test]
fn test_type_text_single_line_unduplicated_rejects_doubled_text() {
    // Arrange / Act
    let unduplicated = single_line_unduplicated("hellohello", "hello");

    // Assert
    assert!(!unduplicated);
}

#[test]
fn test_type_text_single_line_unduplicated_accepts_one_occurrence() {
    // Arrange / Act
    let unduplicated = single_line_unduplicated("hello", "hello");

    // Assert
    assert!(unduplicated);
}

#[test]
fn test_type_text_single_line_unduplicated_accepts_multiline_and_empty() {
    // Arrange / Act
    let multiline = single_line_unduplicated("a\na\n", "a\n");
    let empty = single_line_unduplicated("x", "");

    // Assert
    assert!(multiline);
    assert!(empty);
}

#[test]
fn test_type_text_content_already_present_compares_normalized_values() {
    // Arrange
    let snapshot = field("a\r\nb", AX_TEXT_AREA_ROLE);

    // Act
    let present = content_already_present(&snapshot, "a\nb");

    // Assert
    assert!(present);
}

#[test]
fn test_type_text_content_already_present_is_false_for_a_different_value() {
    // Arrange
    let snapshot = field("other", AX_TEXT_AREA_ROLE);

    // Act
    let present = content_already_present(&snapshot, "hello");

    // Assert
    assert!(!present);
}

#[test]
fn test_type_text_content_already_present_is_false_without_a_value() {
    // Arrange
    let snapshot = FieldSnapshot::default();

    // Act
    let present = content_already_present(&snapshot, "hello");

    // Assert
    assert!(!present);
}

#[test]
fn test_type_text_first_normalized_difference_reports_the_index() {
    // Arrange / Act
    let difference = first_normalized_difference("abc", "abd");

    // Assert
    assert_eq!(difference, Some(2));
}

#[test]
fn test_type_text_first_normalized_difference_reports_prefix_length() {
    // Arrange / Act
    let difference = first_normalized_difference("ab", "abc");

    // Assert
    assert_eq!(difference, Some(2));
}

#[test]
fn test_type_text_first_normalized_difference_is_none_when_equal() {
    // Arrange / Act
    let difference = first_normalized_difference("same", "same");

    // Assert
    assert_eq!(difference, None);
}

#[test]
fn test_type_text_request_from_args_maps_every_field() {
    // Arrange
    let args = Args {
        activate: Some(true),
        app: Some("Notes".to_owned()),
        clear: Some(true),
        index: Some(INDEX),
        pid: Some(PID),
        screenshot_id: Some("shot".to_owned()),
        snapshot_id: Some("snap".to_owned()),
        submit: Some(true),
        text: "hello".to_owned(),
        window_id: Some(WINDOW_ID),
        x: Some(1.0),
        y: Some(2.0),
    };

    // Act
    let request = TypeTextRequest::from_args(PID, &args);

    // Assert
    assert_eq!(request.pid, PID);
    assert_eq!(request.text, "hello");
    assert_eq!(request.index, Some(INDEX));
    assert_eq!(request.window_id, Some(WINDOW_ID));
    assert!(request.submit);
    assert!(request.clear);
    assert!(request.activate);
    assert_eq!(request.x, Some(1.0));
    assert_eq!(request.y, Some(2.0));
    assert!(!request.is_coordinate_input());
}

#[test]
fn test_type_text_request_from_args_defaults_false_and_detects_coordinates() {
    // Arrange
    let args = Args {
        activate: None,
        app: None,
        clear: None,
        index: None,
        pid: None,
        screenshot_id: None,
        snapshot_id: None,
        submit: None,
        text: "hello".to_owned(),
        window_id: None,
        x: Some(4.0),
        y: Some(5.0),
    };

    // Act
    let request = TypeTextRequest::from_args(PID, &args);

    // Assert
    assert!(!request.submit);
    assert!(!request.clear);
    assert!(!request.activate);
    assert!(request.is_coordinate_input());
}

#[test]
fn test_type_text_verified_on_raw_readback_sets_success_fields() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = FieldSnapshot {
        value: Some(String::new()),
        selection: Some(TextRange {
            location: 1,
            length: 2,
        }),
        role: Some(AX_TEXT_AREA_ROLE.to_owned()),
        placeholder: None,
    };
    let observed = field("hello", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family().times(0);
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_INSERT));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_FOREGROUND_TARGETED));
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.window_id, Some(i64::from(WINDOW_ID)));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_DELIVERED_VERIFIED));
    assert_eq!(result.editor_write_diagnosis, None);
}

#[test]
fn test_type_text_verified_after_normalized_readback_sets_foreground_changed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("a\nb");
    let pre_read = field("a\nb", AX_TEXT_AREA_ROLE);
    let observed = field("a\r\nb", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(2)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, true)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::Screenshot,
            })
        });
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_SCREENSHOT)
    );
    assert_eq!(result.foreground_changed, Some(true));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_FOREGROUND_TARGETED));
}

#[test]
fn test_type_text_verified_after_placeholder_prefix_stripped_sets_success() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = with_placeholder("Search ", AX_TEXT_AREA_ROLE, "Search ");
    let observed = with_placeholder("Search hello", AX_TEXT_AREA_ROLE, "Search ");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![None, None]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
}

#[test]
fn test_type_text_verified_with_submit_delivered_keeps_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = field("hello", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_submit()
        .with(eq(PID))
        .times(1)
        .returning(|_| SubmitOutcome::Delivered);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.message.as_deref(), Some(MESSAGE_DELIVERED_VERIFIED));
}

#[test]
fn test_type_text_verified_with_submit_live_editor_missing_sets_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = field("hello", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_submit()
        .with(eq(PID))
        .times(1)
        .returning(|_| SubmitOutcome::LiveEditorMissing);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(
        result.message.as_deref(),
        Some(MESSAGE_SUBMIT_SKIPPED_NO_EDITOR)
    );
}

#[test]
fn test_type_text_verified_with_submit_delivery_failure_reports_platform_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = field("hello", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_submit()
        .with(eq(PID))
        .times(1)
        .returning(|_| SubmitOutcome::DeliveryFailed(PlatformError::Unavailable));
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(result.message, None);
}

#[test]
fn test_type_text_unverified_text_area_returns_diagnosis_without_recovery()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = field("bye", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(STATUS_DID_NOT_VERIFY));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_CONTENT_MISMATCH));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(result.foreground_changed, Some(false));
    let diagnosis = result.editor_write_diagnosis.clone().unwrap_or_default();
    assert_eq!(diagnosis["status"], json!(STATUS_DID_NOT_VERIFY));
    assert_eq!(diagnosis["expected_utf"], json!("hello"));
    assert_eq!(diagnosis["observed_utf"], json!("bye"));
    assert_eq!(diagnosis["expected_normalized_utf"], json!("hello"));
    assert_eq!(diagnosis["observed_normalized_utf"], json!("bye"));
    assert_eq!(diagnosis["expected_normalized_utf16_count"], json!(5));
    assert_eq!(diagnosis["observed_normalized_utf16_count"], json!(3));
    assert_eq!(diagnosis["first_normalized_difference"], json!(0));
    assert_eq!(diagnosis.get("receipt_id"), None);
    assert_eq!(diagnosis.get("transformation"), None);
    Ok(())
}

#[test]
fn test_type_text_unverified_without_renderer_family_does_not_recover() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let observed = field("", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(false);
    host.expect_ax_redeliver().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(STATUS_DID_NOT_VERIFY));
}

#[test]
fn test_type_text_renderer_redelivery_verified_after_sleep_sets_screenshot_backend() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let after_write = field("", "AXTextField");
    let after_sleep = field("hello", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(3)
        .returning(read_values(vec![
            pre_read.clone(),
            after_write,
            after_sleep,
        ]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver()
        .with(
            eq(PID),
            eq(AxRedeliveryRequest {
                index: INDEX,
                window_id: Some(WINDOW_ID),
                expected: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| AxRedelivery::Written);
    host.expect_sleep()
        .with(eq(REDELIVERY_DELAY))
        .times(1)
        .returning(|_| ());
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert_eq!(REDELIVERY_DELAY, Duration::from_millis(1200));
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_SCREENSHOT)
    );
    assert_eq!(result.effect.as_deref(), Some(EFFECT_FOREGROUND_TARGETED));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_DELIVERED_VERIFIED));
}

#[test]
fn test_type_text_renderer_redelivery_mismatch_reports_redelivered_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", "AXTextField");
    let after_write = field("", "AXTextField");
    let after_sleep = field("other", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(3)
        .returning(read_values(vec![
            pre_read.clone(),
            after_write,
            after_sleep,
        ]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver()
        .with(
            eq(PID),
            eq(AxRedeliveryRequest {
                index: INDEX,
                window_id: Some(WINDOW_ID),
                expected: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| AxRedelivery::Written);
    host.expect_sleep()
        .with(eq(REDELIVERY_DELAY))
        .times(1)
        .returning(|_| ());
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.message.as_deref(),
        Some(MESSAGE_REDELIVERED_MISMATCH)
    );
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_INSERT));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_CONTENT_MISMATCH));
    assert_eq!(result.error, None);
    assert!(result.editor_write_diagnosis.is_some());
}

#[test]
fn test_type_text_renderer_redelivery_rejects_doubled_single_line() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = with_placeholder("", "AXTextField", "hello");
    let after_write = with_placeholder("", "AXTextField", "hello");
    let after_sleep = with_placeholder("hellohello", "AXTextField", "hello");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(3)
        .returning(read_values(vec![
            pre_read.clone(),
            after_write,
            after_sleep,
        ]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver()
        .with(
            eq(PID),
            eq(AxRedeliveryRequest {
                index: INDEX,
                window_id: Some(WINDOW_ID),
                expected: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| AxRedelivery::Written);
    host.expect_sleep()
        .with(eq(REDELIVERY_DELAY))
        .times(1)
        .returning(|_| ());
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.message.as_deref(),
        Some(MESSAGE_REDELIVERED_MISMATCH)
    );
}

fn recovery_failure_host(
    pre_read: FieldSnapshot,
    request: &TypeTextRequest,
    outcome: AxRedelivery,
) -> MockTypeTextHost {
    let observed = field("", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(1)
        .returning(front_values(vec![Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver()
        .with(
            eq(PID),
            eq(AxRedeliveryRequest {
                index: INDEX,
                window_id: Some(WINDOW_ID),
                expected: request.text.clone(),
            }),
        )
        .times(1)
        .return_const(outcome);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    host
}

#[test]
fn test_type_text_renderer_redelivery_refused_editing_commands_returns_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let host = recovery_failure_host(pre_read, &request, AxRedelivery::RefusedEditingCommands);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some(MESSAGE_RENDERER_NEEDS_EDITING)
    );
}

#[test]
fn test_type_text_renderer_redelivery_live_editor_missing_returns_recovery_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let host = recovery_failure_host(pre_read, &request, AxRedelivery::LiveEditorMissing);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(MESSAGE_AX_RECOVERY_FAILED));
}

#[test]
fn test_type_text_renderer_redelivery_did_not_verify_returns_redelivery_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let host = recovery_failure_host(pre_read, &request, AxRedelivery::DidNotVerify);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(MESSAGE_AX_REDELIVERY_FAILED));
}

#[test]
fn test_type_text_cancelled_before_start_posts_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let request = indexed_request("hello");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid().times(0);
    host.expect_read_field().times(0);
    host.expect_write_text().times(0);
    host.expect_renderer_editing_family().times(0);
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_type_text_cancelled_after_write_stops_before_redelivery_and_submit() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_after_write = cancel.clone();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(1)
        .returning(front_values(vec![Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(1)
        .returning(read_values(vec![pre_read.clone()]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(move |_, _| {
            cancel_after_write.cancel();
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family().times(0);
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_type_text_cancelled_before_submit_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_before_submit = cancel.clone();
    let clock = no_clock();
    let mut request = indexed_request("hello");
    request.submit = true;
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = field("hello", AX_TEXT_AREA_ROLE);
    let mut values = vec![Some(1), Some(1)].into_iter();
    let mut flags = vec![false, true].into_iter();
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid().times(2).returning(move || {
        flags
            .next()
            .unwrap_or(false)
            .then(|| cancel_before_submit.cancel());
        values.next().flatten()
    });
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_type_text_deadline_passed_returns_deadline_error() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));
    let request = indexed_request("hello");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid().times(0);
    host.expect_read_field().times(0);
    host.expect_write_text().times(0);
    let context = control(&cancel, &clock, Some(Duration::from_secs(10)));

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_type_text_coordinate_input_skips_auto_submit_when_adoption_unverified() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = coordinate_request("hello", true);
    let pre_read = FieldSnapshot::default();
    let expected_write = write_input_for(&request, &pre_read, false);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field().times(0);
    host.expect_write_text()
        .with(eq(PID), eq(expected_write))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family().times(0);
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_INSERT));
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(
        result.message.as_deref(),
        Some(
            format!("{MESSAGE_POSTCONDITION_UNVERIFIED}{SUFFIX_SUBMIT_SKIPPED_REOBSERVE}").as_str()
        )
    );
}

#[test]
fn test_type_text_coordinate_input_without_submit_sets_unverified_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = coordinate_request("hello", false);
    let pre_read = FieldSnapshot::default();
    let expected_write = write_input_for(&request, &pre_read, false);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(2)]));
    host.expect_read_field().times(0);
    host.expect_write_text()
        .with(eq(PID), eq(expected_write))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::Screenshot,
            })
        });
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.foreground_changed, Some(true));
    assert_eq!(
        result.message.as_deref(),
        Some(MESSAGE_POSTCONDITION_UNVERIFIED)
    );
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_SCREENSHOT)
    );
}

#[test]
fn test_type_text_coordinate_write_failure_returns_platform_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = coordinate_request("hello", true);
    let pre_read = FieldSnapshot::default();
    let expected_write = write_input_for(&request, &pre_read, false);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(1)
        .returning(front_values(vec![Some(1)]));
    host.expect_write_text()
        .with(eq(PID), eq(expected_write))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_type_text_indexed_write_failure_returns_platform_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(1)
        .returning(front_values(vec![Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(1)
        .returning(read_values(vec![pre_read.clone()]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| Err(PlatformError::TimedOut));
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
}

#[test]
fn test_type_text_request_is_not_coordinate_input_without_coordinates() {
    // Arrange
    let request = TypeTextRequest {
        x: None,
        y: None,
        ..indexed_request("hello")
    };

    // Act
    let coordinate = request.is_coordinate_input();

    // Assert
    assert!(!coordinate);
}

#[test]
fn test_type_text_first_normalized_difference_reports_longer_expected_boundary() {
    // Arrange / Act
    let difference = first_normalized_difference("abc", "ab");

    // Assert
    assert_eq!(difference, Some(2));
}

#[test]
fn test_type_text_unverified_uses_pre_read_role_when_observed_role_is_missing() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", AX_TEXT_AREA_ROLE);
    let observed = FieldSnapshot {
        value: Some("bye".to_owned()),
        selection: None,
        role: None,
        placeholder: None,
    };
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(STATUS_DID_NOT_VERIFY));
}

#[test]
fn test_type_text_cancelled_before_redelivery_stops_without_ax_write() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_on_renderer = cancel.clone();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = field("", "AXTextField");
    let observed = field("", "AXTextField");
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(1)
        .returning(front_values(vec![Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .returning(move |_| {
            cancel_on_renderer.cancel();
            true
        });
    host.expect_ax_redeliver().times(0);
    host.expect_sleep().times(0);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_type_text_unverified_without_observed_value_uses_empty_observed_text() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let request = indexed_request("hello");
    let pre_read = with_placeholder("", AX_TEXT_AREA_ROLE, "Search ");
    let observed = FieldSnapshot {
        value: None,
        selection: None,
        role: Some(AX_TEXT_AREA_ROLE.to_owned()),
        placeholder: None,
    };
    let mut host = MockTypeTextHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(front_values(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(PID), eq(target()))
        .times(2)
        .returning(read_values(vec![pre_read.clone(), observed]));
    host.expect_write_text()
        .with(eq(PID), eq(write_input_for(&request, &pre_read, false)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(PID))
        .times(1)
        .return_const(false);
    host.expect_submit().times(0);
    let context = control(&cancel, &clock, None);

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert!(!result.ok);
    let diagnosis = result.editor_write_diagnosis.clone().unwrap_or_default();
    assert_eq!(diagnosis["observed_utf"], json!(""));
    assert_eq!(diagnosis["observed_normalized_utf"], json!(""));
}

#[test]
fn test_type_text_coordinate_input_with_only_y_returns_true() {
    // Arrange
    let request = TypeTextRequest {
        pid: PID,
        text: "hello".to_owned(),
        index: None,
        window_id: None,
        submit: false,
        clear: false,
        activate: false,
        x: None,
        y: Some(2.0),
    };

    // Act
    let coordinate = request.is_coordinate_input();

    // Assert
    assert!(coordinate);
}
