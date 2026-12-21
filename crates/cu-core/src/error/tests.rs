// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for `ToolFailure` and the observed error-code wire literals.

use serde_json::json;

use super::{ObservedErrorCode, PermissionRecovery, RecordingError, ToolFailure};

#[test]
fn test_error_bad_args_into_result_renders_exact_bad_args() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let failure = ToolFailure::BadArgs;

    // Act
    let text = failure.to_string();
    let value = serde_json::to_value(failure.into_result())?;

    // Assert
    assert_eq!(text, "bad args");
    assert_eq!(text.len(), 8);
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
    Ok(())
}

#[test]
fn test_error_permission_into_result_renders_recovery_fields()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let failure = ToolFailure::Permission(PermissionRecovery::accessibility());

    // Act
    let text = failure.to_string();
    let value = serde_json::to_value(failure.into_result())?;

    // Assert
    assert_eq!(text, "permission denied");
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "permission denied",
            "recovery": {
                "permission": "accessibility",
                "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                "retry_after": "1",
            },
        })
    );
    Ok(())
}

#[test]
fn test_error_preflight_without_code_carries_literal_in_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let failure = ToolFailure::preflight("window activation failed");

    // Act
    let text = failure.to_string();
    let value = serde_json::to_value(failure.into_result())?;

    // Assert
    assert_eq!(text, "window activation failed");
    assert_eq!(
        value,
        json!({"ok": false, "error": "window activation failed"})
    );
    Ok(())
}

#[test]
fn test_error_observed_codes_render_exact_wire_literals() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let native_sheet = ToolFailure::observed(
        ObservedErrorCode::NativeSheetGuard,
        "target is blocked by an attached child sheet",
    );
    let stale = ToolFailure::observed(ObservedErrorCode::StaleWindow, "window_id 7 is gone");
    let unverifiable =
        ToolFailure::observed(ObservedErrorCode::Unverifiable, "AXShowMenu delivered once");
    let ax_move = ToolFailure::observed(ObservedErrorCode::AxWindowMove, "AXPosition refused");

    // Act
    let native_value = serde_json::to_value(native_sheet.into_result())?;
    let stale_value = serde_json::to_value(stale.into_result())?;
    let unverifiable_value = serde_json::to_value(unverifiable.into_result())?;
    let ax_value = serde_json::to_value(ax_move.into_result())?;

    // Assert
    assert_eq!(
        ObservedErrorCode::NativeSheetGuard.as_str(),
        "native_sheet_guard"
    );
    assert_eq!(ObservedErrorCode::StaleWindow.as_str(), "stale_window");
    assert_eq!(ObservedErrorCode::Unverifiable.as_str(), "unverifiable");
    assert_eq!(ObservedErrorCode::AxWindowMove.as_str(), "ax_window_move");
    assert_eq!(
        native_value,
        json!({
            "ok": false,
            "error": "target is blocked by an attached child sheet",
            "error_code": "native_sheet_guard",
        })
    );
    assert_eq!(
        stale_value,
        json!({
            "ok": false,
            "error": "window_id 7 is gone",
            "error_code": "stale_window",
        })
    );
    assert_eq!(
        unverifiable_value,
        json!({
            "ok": false,
            "error": "AXShowMenu delivered once",
            "error_code": "unverifiable",
        })
    );
    assert_eq!(
        ax_value,
        json!({
            "ok": false,
            "error": "AXPosition refused",
            "error_code": "ax_window_move",
        })
    );
    Ok(())
}

#[test]
fn test_error_reexports_permission_recovery_definition_site() {
    // Arrange
    let from_error: PermissionRecovery = super::PermissionRecovery::accessibility();
    let from_result: crate::result::PermissionRecovery =
        crate::result::PermissionRecovery::accessibility();

    // Act
    let equal = from_error == from_result;

    // Assert
    assert!(equal);
    assert_eq!(from_error.permission, "accessibility");
    assert_eq!(from_error.retry_after, "1");
}

#[test]
fn test_error_recording_codes_render_exact_wire_literals() {
    // Act
    let codes = (
        RecordingError::SessionBusy.as_str(),
        RecordingError::InvalidSession.as_str(),
        RecordingError::ConsentRequired.as_str(),
        RecordingError::WriteFailure.as_str(),
        RecordingError::LimitExpired.as_str(),
        RecordingError::JournalCap.as_str(),
        RecordingError::Traversal.as_str(),
    );

    // Assert
    assert_eq!(
        codes,
        (
            "session_busy",
            "invalid_session",
            "consent_required",
            "write_failure",
            "limit_expired",
            "journal_cap",
            "traversal",
        )
    );
}

#[test]
fn test_error_recording_messages_render_each_variant() {
    // Act
    let messages = (
        (
            RecordingError::SessionBusy.message(),
            RecordingError::SessionBusy.to_string(),
        ),
        (
            RecordingError::InvalidSession.message(),
            RecordingError::InvalidSession.to_string(),
        ),
        (
            RecordingError::ConsentRequired.message(),
            RecordingError::ConsentRequired.to_string(),
        ),
        (
            RecordingError::WriteFailure.message(),
            RecordingError::WriteFailure.to_string(),
        ),
        (
            RecordingError::LimitExpired.message(),
            RecordingError::LimitExpired.to_string(),
        ),
        (
            RecordingError::JournalCap.message(),
            RecordingError::JournalCap.to_string(),
        ),
        (
            RecordingError::Traversal.message(),
            RecordingError::Traversal.to_string(),
        ),
    );

    // Assert
    assert_eq!(
        messages,
        (
            (
                "another recording session is live",
                "another recording session is live".to_owned(),
            ),
            (
                "the recording session is not live",
                "the recording session is not live".to_owned(),
            ),
            (
                "recording.start requires consent: true",
                "recording.start requires consent: true".to_owned(),
            ),
            (
                "the recording files could not be written",
                "the recording files could not be written".to_owned(),
            ),
            (
                "the recording time limit expired",
                "the recording time limit expired".to_owned(),
            ),
            (
                "the action journal reached its cap",
                "the action journal reached its cap".to_owned(),
            ),
            (
                "the session id escapes the recordings root",
                "the session id escapes the recordings root".to_owned(),
            ),
        )
    );
    let boxed: Box<dyn std::error::Error> = Box::new(RecordingError::Traversal);
    assert_eq!(
        boxed.to_string(),
        "the session id escapes the recordings root"
    );
}
