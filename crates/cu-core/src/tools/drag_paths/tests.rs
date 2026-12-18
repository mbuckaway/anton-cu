// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `drag_paths` result envelope (RE4 RT45).

use serde_json::json;

use super::Result as DragPathsResult;

#[test]
fn test_drag_paths_result_success_serializes_ok_and_recovered_fields()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    // Act
    let success = DragPathsResult::success(vec![true, true], 42, Some(false));

    // Assert
    assert_eq!(
        serde_json::to_value(&success)?,
        json!({
            "ok": true,
            "error": null,
            "results": [true, true],
            "delivered": 2,
            "total": 2,
            "ms": 42,
            "cursor_in_window": false,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_omits_absent_cursor_in_window()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    // Act
    let success = DragPathsResult::success(vec![true], 0, None);

    // Assert
    assert_eq!(
        serde_json::to_value(&success)?,
        json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_failure_replicates_false_results()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    // Act
    let failure = DragPathsResult::failure("bad", 3, 7, Some(true));

    // Assert
    assert_eq!(
        serde_json::to_value(&failure)?,
        json!({
            "ok": false,
            "error": "bad",
            "results": [false, false, false],
            "delivered": 0,
            "total": 3,
            "ms": 7,
            "cursor_in_window": true,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_from_results_pads_and_counts_delivered()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    // Act
    let partial =
        DragPathsResult::from_results(vec![true], 3, 9, Some(true), Some("aborted".to_owned()));

    // Assert
    assert_eq!(
        serde_json::to_value(&partial)?,
        json!({
            "ok": false,
            "error": "aborted",
            "results": [true, false, false],
            "delivered": 1,
            "total": 3,
            "ms": 9,
            "cursor_in_window": true,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_with_false_entry_is_not_ok()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    // Act
    let partial = DragPathsResult::success(vec![true, false], 5, None);

    // Assert
    assert!(!partial.ok);
    assert_eq!(partial.delivered, Some(1));
    assert_eq!(partial.total, Some(2));
    Ok(())
}

#[test]
fn test_drag_paths_result_round_trips_missing_error_and_optionals()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let value = json!({"ok": true, "results": [true], "delivered": 1, "total": 1, "ms": 0});

    // Act
    let decoded: DragPathsResult = serde_json::from_value(value)?;

    // Assert
    assert_eq!(decoded, DragPathsResult::success(vec![true], 0, None));
    Ok(())
}
