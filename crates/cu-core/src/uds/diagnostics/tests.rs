// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the interruption diagnostics line.

use serde_json::{Map, Value, json};

use super::{
    DEFAULT_STAGE, Diagnostics, REASON_CANCELLED, REASON_DEADLINE_EXCEEDED, REASON_DISCONNECTED,
    record, record_with,
};

fn keys_of(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

fn parsed(line: &str) -> Result<Value, serde_json::Error> {
    serde_json::from_str(line)
}

#[test]
fn test_diagnostics_reason_literals_are_exact() {
    // Assert
    assert_eq!(REASON_DISCONNECTED, "disconnected");
    assert_eq!(REASON_DISCONNECTED.len(), 12);
    assert_eq!(REASON_CANCELLED, "cancelled");
    assert_eq!(REASON_CANCELLED.len(), 9);
    assert_eq!(REASON_DEADLINE_EXCEEDED, "deadline_exceeded");
    assert_eq!(REASON_DEADLINE_EXCEEDED.len(), 17);
}

#[test]
fn test_diagnostics_default_stage_is_queue_and_timings_are_zero() {
    // Act
    let diagnostics = Diagnostics::default();

    // Assert
    assert_eq!(DEFAULT_STAGE, "queue");
    assert_eq!(diagnostics.stage, "queue");
    assert_eq!(diagnostics.queue_ms, 0);
    assert_eq!(diagnostics.permission_ms, 0);
    assert_eq!(diagnostics.ax_ms, 0);
    assert_eq!(diagnostics.capture_ms, 0);
}

#[test]
fn test_diagnostics_record_disconnected_has_the_frozen_key_set()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let line = record("req-1", "list_apps", REASON_DISCONNECTED);
    let value = parsed(&line)?;

    // Assert
    assert_eq!(
        keys_of(&value),
        vec![
            "ax_ms".to_owned(),
            "capture_ms".to_owned(),
            "error_code".to_owned(),
            "method".to_owned(),
            "permission_ms".to_owned(),
            "queue_ms".to_owned(),
            "request_id".to_owned(),
            "stage".to_owned(),
        ]
    );
    assert_eq!(
        value,
        json!({
            "request_id": "req-1",
            "method": "list_apps",
            "error_code": "disconnected",
            "stage": "queue",
            "queue_ms": 0,
            "permission_ms": 0,
            "ax_ms": 0,
            "capture_ms": 0,
        })
    );
    Ok(())
}

#[test]
fn test_diagnostics_record_cancelled_reason_is_verbatim() -> Result<(), Box<dyn std::error::Error>>
{
    // Act
    let line = record("req-2", "get_app_state", REASON_CANCELLED);
    let value = parsed(&line)?;

    // Assert
    assert_eq!(value["request_id"], json!("req-2"));
    assert_eq!(value["method"], json!("get_app_state"));
    assert_eq!(value["error_code"], json!("cancelled"));
    assert_eq!(value["error_code"].as_str().map(str::len), Some(9));
    Ok(())
}

#[test]
fn test_diagnostics_record_deadline_reason_is_verbatim() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let line = record("req-3", "type_text", REASON_DEADLINE_EXCEEDED);
    let value = parsed(&line)?;

    // Assert
    assert_eq!(value["request_id"], json!("req-3"));
    assert_eq!(value["method"], json!("type_text"));
    assert_eq!(value["error_code"], json!("deadline_exceeded"));
    assert_eq!(value["error_code"].as_str().map(str::len), Some(17));
    Ok(())
}

#[test]
fn test_diagnostics_record_is_one_compact_line_with_a_trailing_newline()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let line = record("req-4", "list_apps", REASON_CANCELLED);

    // Assert
    assert_eq!(line.matches('\n').count(), 1);
    assert!(line.ends_with('\n'));
    assert!(!line.contains(": "));
    assert!(!line.contains(", "));
    assert!(!line.contains(" {"));
    let value = parsed(&line)?;
    assert_eq!(value["request_id"], json!("req-4"));
    Ok(())
}

#[test]
fn test_diagnostics_record_with_merges_request_fields_over_custom_timings()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let diagnostics = Diagnostics {
        stage: "ax".to_owned(),
        queue_ms: 12,
        permission_ms: 3,
        ax_ms: 45,
        capture_ms: 6,
    };

    // Act
    let line = record_with("req-5", "click", REASON_DEADLINE_EXCEEDED, &diagnostics);
    let value = parsed(&line)?;

    // Assert
    assert_eq!(keys_of(&value).len(), 8);
    assert_eq!(value["request_id"], json!("req-5"));
    assert_eq!(value["method"], json!("click"));
    assert_eq!(value["error_code"], json!("deadline_exceeded"));
    assert_eq!(value["stage"], json!("ax"));
    assert_eq!(value["queue_ms"], json!(12));
    assert_eq!(value["permission_ms"], json!(3));
    assert_eq!(value["ax_ms"], json!(45));
    assert_eq!(value["capture_ms"], json!(6));
    assert_eq!(line.matches('\n').count(), 1);
    Ok(())
}

#[test]
fn test_diagnostics_record_with_default_matches_record() {
    // Arrange
    let diagnostics = Diagnostics::default();

    // Act
    let first = record("req-6", "list_apps", REASON_DISCONNECTED);
    let second = record_with("req-6", "list_apps", REASON_DISCONNECTED, &diagnostics);

    // Assert
    assert_eq!(first, second);
}

#[test]
fn test_diagnostics_record_preserves_empty_request_id_and_method()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let line = record("", "", REASON_CANCELLED);
    let value: Map<String, Value> = serde_json::from_str(&line)?;

    // Assert
    assert_eq!(value.get("request_id"), Some(&json!("")));
    assert_eq!(value.get("method"), Some(&json!("")));
    assert_eq!(value.get("error_code"), Some(&json!("cancelled")));
    Ok(())
}

#[test]
fn test_diagnostics_record_preserves_u64_max_timings() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let diagnostics = Diagnostics {
        stage: "capture".to_owned(),
        queue_ms: u64::MAX,
        permission_ms: u64::MAX,
        ax_ms: u64::MAX,
        capture_ms: u64::MAX,
    };

    // Act
    let line = record_with("req-7", "click", REASON_CANCELLED, &diagnostics);
    let value = parsed(&line)?;

    // Assert
    assert_eq!(value["queue_ms"], json!(u64::MAX));
    assert_eq!(value["permission_ms"], json!(u64::MAX));
    assert_eq!(value["ax_ms"], json!(u64::MAX));
    assert_eq!(value["capture_ms"], json!(u64::MAX));
    Ok(())
}
