// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pending-editor-write safety ladder and replay predicate.

use uuid::Uuid;

use super::{
    AssessRequest, Decision, EditAuthorization, Entry, FORMAT_TEXT, LaunchDate, Operation,
    PendingEditorWrites, Scope, UnverifiedWrite, is_replay,
};

const PID: i32 = 42;
const OTHER_PID: i32 = 7;

fn id(value: u128) -> Uuid {
    Uuid::from_u128(value)
}

fn scope(pid: i32, launch_bits: u64, window: Option<&str>) -> Scope {
    Scope {
        pid,
        launch_date: LaunchDate::from_bits(launch_bits),
        window: window.map(str::to_owned),
    }
}

fn main_scope() -> Scope {
    scope(PID, 1, Some("main"))
}

fn edit(text: &str, clear: bool, format: &str) -> Operation {
    Operation::Edit {
        text: text.to_owned(),
        clear,
        format: format.to_owned(),
    }
}

fn entry(entry_id: Uuid, operation: Operation) -> Entry {
    Entry {
        id: entry_id,
        operation,
        expected_content: None,
        allows_replacement_confirmation: false,
        reconciled: false,
        transformed: false,
        earlier_unverified: Vec::new(),
        continuation_matches: None,
        continuation_preparation_matches: None,
        edit_authorization: None,
        continuation_target_matches: None,
        confirms_original_effect: Box::new(|| false),
        confirms_transformed_effect: None,
    }
}

fn seeded(seed_scope: &Scope, seed_entry: Entry) -> PendingEditorWrites {
    let mut pending = PendingEditorWrites::new();
    pending.insert(seed_scope.clone(), seed_entry);
    pending
}

fn request<'a>(
    pid: i32,
    scope: Option<&'a Scope>,
    operation: &'a Operation,
    target: Option<&'a str>,
) -> AssessRequest<'a> {
    AssessRequest {
        pid,
        scope,
        operation,
        requested_target: target,
    }
}

mod r#in {
    use super::*;

    #[test]
    fn in20_pending_editor_ladder() {
        // Arrange
        let entry_id = id(1);
        let main = main_scope();
        let mut pending = seeded(&main, entry(entry_id, edit("hello", false, "text")));

        // Act / Assert — decision tags 0..4
        assert_eq!(Decision::Blocked(entry_id).tag(), 0);
        assert_eq!(
            Decision::Acknowledged {
                id: entry_id,
                requires_formatting_verification: false,
            }
            .tag(),
            1
        );
        assert_eq!(Decision::AcknowledgedTransformation(entry_id).tag(), 2);
        assert_eq!(Decision::AcknowledgedUnverified(entry_id).tag(), 3);
        assert_eq!(Decision::Allow.tag(), 4);

        // Act / Assert — no scope blocks when any record exists for the pid
        let other = Operation::Other;
        let blocked = pending.assess(&request(PID, None, &other, None), |_| false);
        let allowed_pid = pending.assess(&request(OTHER_PID, None, &other, None), |_| false);
        assert_eq!(blocked, Decision::Blocked(entry_id));
        assert_eq!(allowed_pid, Decision::Allow);

        // Act / Assert — unknown scope and relaunch allow
        let relaunched = scope(PID, 2, Some("main"));
        let other_window = scope(PID, 1, Some("other"));
        let unknown = pending.assess(&request(PID, Some(&relaunched), &other, None), |_| false);
        let wrong_window =
            pending.assess(&request(PID, Some(&other_window), &other, None), |_| false);
        assert_eq!(unknown, Decision::Allow);
        assert_eq!(wrong_window, Decision::Allow);
        assert_eq!(pending.entry(&main).map(|stored| stored.id), Some(entry_id));

        // Act / Assert — is_replay clear asymmetry
        assert!(is_replay(
            &edit("hello", false, "text"),
            &edit("hello", true, "text"),
            None
        ));
        assert!(is_replay(
            &edit("hello", true, "text"),
            &edit("hello", true, "text"),
            None
        ));
        assert!(is_replay(
            &edit("hello", true, "text"),
            &edit("hello", false, "text"),
            Some("hello")
        ));
        assert!(!is_replay(
            &edit("hello", true, "text"),
            &edit("hello", false, "text"),
            None
        ));
        assert!(!is_replay(
            &edit("hello", true, "text"),
            &edit("hello", false, "text"),
            Some("other")
        ));

        // Act / Assert — continuation requires edit with format "text"
        let continuation_entry = |operation: Operation| Entry {
            continuation_matches: Some(Box::new(|| true)),
            ..entry(entry_id, operation)
        };
        let mut non_edit = seeded(&main, continuation_entry(Operation::ReturnKey));
        let non_edit_decision = non_edit
            .assess(&request(PID, Some(&main), &Operation::Other, None), |_| {
                false
            });
        assert_eq!(non_edit_decision, Decision::Blocked(entry_id));

        let mut non_text = seeded(&main, continuation_entry(Operation::Other));
        let non_text_decision = non_text.assess(
            &request(PID, Some(&main), &edit("hello", false, "md"), None),
            |_| false,
        );
        assert_eq!(non_text_decision, Decision::Blocked(entry_id));

        let continuation_op = edit("hello", false, "text");
        let mut text = seeded(&main, continuation_entry(Operation::Other));
        let text_decision = text.assess(&request(PID, Some(&main), &continuation_op, None), |_| {
            false
        });
        assert_eq!(text_decision, Decision::Allow);
        assert_eq!(
            text.entry(&main)
                .and_then(|stored| stored.edit_authorization.clone()),
            Some(EditAuthorization::Continuation(continuation_op))
        );
    }
}

#[test]
fn test_pending_writes_is_replay_identical_operations_return_true() {
    // Arrange
    let edit_op = edit("abc", true, "text");

    // Act
    let same_edit = is_replay(&edit_op, &edit_op, None);
    let same_return = is_replay(&Operation::ReturnKey, &Operation::ReturnKey, None);
    let same_other = is_replay(&Operation::Other, &Operation::Other, None);

    // Assert
    assert!(same_edit);
    assert!(same_return);
    assert!(same_other);
}

#[test]
fn test_pending_writes_is_replay_different_text_returns_false() {
    // Arrange
    let new_op = edit("abc", false, "text");
    let original = edit("xyz", false, "text");

    // Act
    let result = is_replay(&new_op, &original, Some("xyz"));

    // Assert
    assert!(!result);
}

#[test]
fn test_pending_writes_is_replay_different_format_returns_false() {
    // Arrange
    let new_op = edit("abc", false, "md");
    let original = edit("abc", false, "text");

    // Act
    let result = is_replay(&new_op, &original, Some("abc"));

    // Assert
    assert!(!result);
}

#[test]
fn test_pending_writes_is_replay_different_operation_case_returns_false() {
    // Arrange
    let edit_op = edit("abc", false, "text");

    // Act
    let new_edit_original_other = is_replay(&edit_op, &Operation::Other, Some("abc"));
    let new_other_original_edit = is_replay(&Operation::Other, &edit_op, Some("abc"));
    let new_return_original_other = is_replay(&Operation::ReturnKey, &Operation::Other, None);

    // Assert
    assert!(!new_edit_original_other);
    assert!(!new_other_original_edit);
    assert!(!new_return_original_other);
}

#[test]
fn test_pending_writes_assess_without_scope_blocks_when_pid_record_exists() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(&main, entry(entry_id, Operation::Other));
    let operation = Operation::Other;

    // Act
    let result = pending.assess(&request(PID, None, &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_without_scope_allows_when_no_pid_record() {
    // Arrange
    let other_scope = scope(OTHER_PID, 1, Some("main"));
    let mut pending = seeded(&other_scope, entry(id(1), Operation::Other));
    let operation = Operation::Other;

    // Act
    let result = pending.assess(&request(PID, None, &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Allow);
}

#[test]
fn test_pending_writes_assess_unknown_scope_allows_without_mutation() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(&main, entry(entry_id, Operation::Other));
    let relaunched = scope(PID, 2, Some("main"));
    let operation = Operation::Other;

    // Act
    let result = pending.assess(&request(PID, Some(&relaunched), &operation, None), |_| {
        false
    });

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(pending.entry(&main).map(|stored| stored.id), Some(entry_id));
    assert_eq!(
        pending.entry(&main).map(|stored| stored.reconciled),
        Some(false)
    );
    assert_eq!(pending.entry(&relaunched).map(|stored| stored.id), None);
}

#[test]
fn test_pending_writes_assess_clears_stale_edit_authorization() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let stale = EditAuthorization::Correction(edit("old", false, "text"));
    let mut pending = seeded(
        &main,
        Entry {
            edit_authorization: Some(stale),
            operation: edit("old", false, "text"),
            ..entry(entry_id, edit("old", false, "text"))
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
    assert_eq!(
        pending
            .entry(&main)
            .and_then(|stored| stored.edit_authorization.clone()),
        None
    );
}

#[test]
fn test_pending_writes_assess_confirmed_original_replay_acknowledges_text() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            reconciled: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
}

#[test]
fn test_pending_writes_assess_confirmed_original_replay_markdown_requires_verification() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "md");
    let mut pending = seeded(
        &main,
        Entry {
            reconciled: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: true,
        }
    );
}

#[test]
fn test_pending_writes_assess_confirmed_original_replay_non_edit_acknowledges() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            reconciled: true,
            ..entry(entry_id, Operation::ReturnKey)
        },
    );

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &Operation::ReturnKey, None),
        |_| false,
    );

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
}

#[test]
fn test_pending_writes_assess_confirmed_original_non_replay_allows_and_removes_entry() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            reconciled: true,
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(pending.entry(&main).map(|stored| stored.id), None);
}

#[test]
fn test_pending_writes_assess_confirms_original_closure_reconciles() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            confirms_original_effect: Box::new(|| true),
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
    assert_eq!(
        pending.entry(&main).map(|stored| stored.reconciled),
        Some(true)
    );
}

#[test]
fn test_pending_writes_assess_transformed_replay_acknowledges_transformation() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            transformed: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::AcknowledgedTransformation(entry_id));
}

#[test]
fn test_pending_writes_assess_confirms_transformed_closure_sets_transformed() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            confirms_transformed_effect: Some(Box::new(|| true)),
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::AcknowledgedTransformation(entry_id));
    assert_eq!(
        pending.entry(&main).map(|stored| stored.transformed),
        Some(true)
    );
}

#[test]
fn test_pending_writes_assess_transformed_non_replay_edit_stores_correction() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            transformed: true,
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(
        pending
            .entry(&main)
            .and_then(|stored| stored.edit_authorization.clone()),
        Some(EditAuthorization::Correction(operation))
    );
}

#[test]
fn test_pending_writes_assess_transformed_non_replay_non_edit_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            transformed: true,
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &Operation::ReturnKey, None),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
    assert_eq!(
        pending.entry(&main).map(|stored| stored.transformed),
        Some(true)
    );
}

#[test]
fn test_pending_writes_assess_confirms_transformed_false_falls_through_to_block() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            confirms_transformed_effect: Some(Box::new(|| false)),
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_acknowledges_and_reconciles() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |entry| {
        entry.allows_replacement_confirmation
    });

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
    assert_eq!(
        pending.entry(&main).map(|stored| stored.reconciled),
        Some(true)
    );
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_non_edit_acknowledges() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: true,
            operation: Operation::ReturnKey,
            ..entry(entry_id, Operation::ReturnKey)
        },
    );

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &Operation::ReturnKey, None),
        |_| true,
    );

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_non_text_format_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "md");
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| true);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_disabled_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: false,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| true);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_rejects_closure_false() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: true,
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_replacement_confirmation_non_replay_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            allows_replacement_confirmation: true,
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| true);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_replay_acknowledges_unverified() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::AcknowledgedUnverified(entry_id));
}

#[test]
fn test_pending_writes_assess_earlier_unverified_replay_acknowledges_unverified() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "abc".to_owned(),
                clear: false,
                format: FORMAT_TEXT.to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::AcknowledgedUnverified(entry_id));
}

#[test]
fn test_pending_writes_assess_earlier_unverified_mismatch_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "other".to_owned(),
                clear: true,
                format: "md".to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_non_edit_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &Operation::ReturnKey, None),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_non_text_format_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "md");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_without_target_uses_matches_closure() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(
        pending
            .entry(&main)
            .and_then(|stored| stored.edit_authorization.clone()),
        Some(EditAuthorization::Continuation(operation))
    );
}

#[test]
fn test_pending_writes_assess_continuation_missing_matches_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "other".to_owned(),
                clear: false,
                format: FORMAT_TEXT.to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_matches_false_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| false)),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_matching_target_allows() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            continuation_target_matches: Some(Box::new(|target| target == "field")),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &operation, Some("field")),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(
        pending
            .entry(&main)
            .and_then(|stored| stored.edit_authorization.clone()),
        Some(EditAuthorization::Continuation(operation))
    );
}

#[test]
fn test_pending_writes_assess_continuation_wrong_target_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            continuation_target_matches: Some(Box::new(|target| target == "field")),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &operation, Some("other")),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_missing_target_check_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &operation, Some("field")),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_continuation_target_matches_but_matches_false_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| false)),
            continuation_target_matches: Some(Box::new(|target| target == "field")),
            ..entry(entry_id, Operation::Other)
        },
    );
    let operation = edit("abc", false, "text");

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &operation, Some("field")),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_retires_stale_continuation_when_original_confirmed() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            continuation_preparation_matches: Some(Box::new(|| true)),
            confirms_original_effect: Box::new(|| true),
            operation: operation.clone(),
            ..entry(entry_id, operation.clone())
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(
        result,
        Decision::Acknowledged {
            id: entry_id,
            requires_formatting_verification: false,
        }
    );
    assert_eq!(
        pending.entry(&main).map(|stored| stored.reconciled),
        Some(true)
    );
    assert_eq!(
        pending
            .entry(&main)
            .map(|stored| stored.continuation_matches.is_none()),
        Some(true)
    );
    assert_eq!(
        pending
            .entry(&main)
            .map(|stored| stored.continuation_preparation_matches.is_none()),
        Some(true)
    );
}

#[test]
fn test_pending_writes_assess_retired_continuation_non_replay_allows_and_removes() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let original = edit("old", false, "text");
    let mut pending = seeded(
        &main,
        Entry {
            continuation_matches: Some(Box::new(|| true)),
            confirms_original_effect: Box::new(|| true),
            operation: original.clone(),
            ..entry(entry_id, original)
        },
    );
    let operation = edit("new", false, "text");

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Allow);
    assert_eq!(pending.entry(&main).map(|stored| stored.id), None);
}

#[test]
fn test_pending_writes_launch_date_round_trips_bits() {
    // Arrange
    let date = LaunchDate::from_bits(0x0123_4567_89ab_cdef);

    // Act
    let bits = date.to_bits();

    // Assert
    assert_eq!(bits, 0x0123_4567_89ab_cdef);
}

#[test]
fn test_pending_writes_assess_non_edit_with_history_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "abc".to_owned(),
                clear: false,
                format: FORMAT_TEXT.to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(
        &request(PID, Some(&main), &Operation::ReturnKey, None),
        |_| false,
    );

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_record_unverified_blocks_and_reports_id() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let main = scope(PID, 9, Some("7"));

    // Act
    let recorded = pending.record_unverified(main.clone(), Operation::Other);
    let empty = pending.is_empty();
    let blocked = pending.assess(&request(PID, Some(&main), &Operation::Other, None), |_| {
        false
    });
    let none = pending.has_pending(PID, None);
    let same = pending.has_pending(PID, Some("7"));
    let other_window = pending.has_pending(PID, Some("8"));
    let other_pid = pending.has_pending(OTHER_PID, Some("7"));
    let debug = format!("{pending:?}");

    // Assert
    assert!(!empty);
    assert_eq!(blocked, Decision::Blocked(recorded));
    assert_eq!(blocked.blocked_id(), Some(recorded));
    assert_eq!(Decision::Allow.blocked_id(), None);
    assert!(none);
    assert!(same);
    assert!(!other_window);
    assert!(!other_pid);
    assert!(debug.contains("PendingEditorWrites"));
    assert_eq!(pending.entry(&main).map(|entry| entry.id), Some(recorded));
}

#[test]
fn test_pending_writes_has_pending_windowless_scope_matches_any_window() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    pending.record_unverified(scope(PID, 9, None), Operation::Other);

    // Act / Assert
    assert!(pending.has_pending(PID, None));
    assert!(pending.has_pending(PID, Some("7")));
    assert!(pending.has_pending(PID, Some("8")));
}

#[test]
fn test_pending_writes_assess_earlier_unverified_clear_mismatch_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, FORMAT_TEXT);
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "abc".to_owned(),
                clear: true,
                format: FORMAT_TEXT.to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}

#[test]
fn test_pending_writes_assess_earlier_unverified_format_mismatch_blocks() {
    // Arrange
    let entry_id = id(1);
    let main = main_scope();
    let operation = edit("abc", false, FORMAT_TEXT);
    let mut pending = seeded(
        &main,
        Entry {
            earlier_unverified: vec![UnverifiedWrite {
                text: "abc".to_owned(),
                clear: false,
                format: "md".to_owned(),
            }],
            ..entry(entry_id, Operation::Other)
        },
    );

    // Act
    let result = pending.assess(&request(PID, Some(&main), &operation, None), |_| false);

    // Assert
    assert_eq!(result, Decision::Blocked(entry_id));
}
