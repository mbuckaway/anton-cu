// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the action journal (RT84).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::{
    ActionJournal, ActionOutcome, DEFAULT_MAX_PENDING_ACTIONS, DEFAULT_MAX_QUEUED_BYTES,
    DEFAULT_MAX_QUEUED_ITEMS, DropReason, FILENAME, JournalCaps, Ticket, journal_temp_path,
};
use crate::error::RecordingError;
use crate::paths::FILE_MODE;
use crate::record::attribution::RecordedActionClient;

type TestError = Box<dyn std::error::Error>;

const SESSION_ID: &str = "33333333-3333-4333-8333-333333333333";
const OTHER_SESSION_ID: &str = "99999999-9999-4999-8999-999999999999";
const TASK_A: &str = "44444444-4444-4444-8444-444444444444";
const TASK_B: &str = "66666666-6666-4666-8666-666666666666";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn create_directory(label: &str) -> Result<PathBuf, TestError> {
    let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "anton-cu-record-journal-{label}-{}-{serial}",
        std::process::id()
    ));
    fs::create_dir_all(&directory)?;
    Ok(directory)
}

fn read_lines(directory: &Path) -> Result<Vec<Value>, TestError> {
    let text = fs::read_to_string(directory.join(FILENAME))?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| -> Result<Value, TestError> { Ok(serde_json::from_str(line)?) })
        .collect()
}

fn default_caps() -> JournalCaps {
    JournalCaps {
        max_queued_items: 64,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 4,
    }
}

#[test]
fn test_journal_filename_is_actions_jsonl() {
    // Act
    let name = FILENAME;

    // Assert
    assert_eq!(name, "actions.jsonl");
}

#[test]
fn test_journal_default_caps_are_positive() {
    // Arrange
    let caps = JournalCaps::default();

    // Act
    let values = (
        caps.max_queued_items,
        caps.max_queued_bytes,
        caps.max_pending_actions,
    );

    // Assert
    assert_eq!(
        values,
        (
            DEFAULT_MAX_QUEUED_ITEMS,
            DEFAULT_MAX_QUEUED_BYTES,
            DEFAULT_MAX_PENDING_ACTIONS
        )
    );
    assert!(caps.max_queued_items > 0);
    assert!(caps.max_queued_bytes > 0);
    assert!(caps.max_pending_actions > 0);
}

#[test]
fn test_journal_drop_reason_as_str_names_each_reason() {
    // Act
    let reasons = [
        DropReason::QueuedItems.as_str(),
        DropReason::QueuedBytes.as_str(),
        DropReason::PendingActions.as_str(),
    ];

    // Assert
    assert_eq!(reasons, ["queued_items", "queued_bytes", "pending_actions"]);
}

#[test]
fn test_journal_action_outcome_as_str_names_each_outcome() {
    // Act
    let outcomes = [
        ActionOutcome::Ok.as_str(),
        ActionOutcome::Error.as_str(),
        ActionOutcome::Cancelled.as_str(),
        ActionOutcome::Cutoff.as_str(),
    ];

    // Assert
    assert_eq!(outcomes, ["ok", "error", "cancelled", "cutoff"]);
}

#[test]
fn test_journal_begin_without_session_returns_none() -> Result<(), TestError> {
    // Arrange
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));

    // Act
    let ticket = journal.begin("action-1", &client, "list_apps", None)?;

    // Assert
    assert_eq!(ticket, None);
    assert_eq!(journal.dropped_count(DropReason::PendingActions), 0);
    Ok(())
}

#[test]
fn test_journal_begin_session_creates_private_actions_file() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("begin")?;
    let mut journal = ActionJournal::new(default_caps());

    // Act
    journal.begin_session(SESSION_ID, &directory, Some(TASK_A))?;
    let mode = fs::metadata(directory.join(FILENAME))?.permissions().mode() & 0o777;
    let written = journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    let expected_path = directory.join(FILENAME);
    assert_eq!(mode, FILE_MODE);
    assert_eq!(journal.session_id(), Some(SESSION_ID));
    assert_eq!(journal.path(), Some(expected_path.as_path()));
    assert_eq!(written, 1);
    assert_eq!(lines[0]["phase"], json!("session_begin"));
    assert_eq!(lines[0]["session_id"], json!(SESSION_ID));
    assert_eq!(lines[0]["task_id"], json!(TASK_A));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_begin_session_second_session_returns_session_busy() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("busy")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;

    // Act
    let second = journal.begin_session(OTHER_SESSION_ID, &directory, None);

    // Assert
    assert_eq!(second, Err(RecordingError::SessionBusy));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_begin_session_missing_directory_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let parent = create_directory("missing")?;
    let directory = parent.join("absent");
    let mut journal = ActionJournal::new(default_caps());

    // Act
    let result = journal.begin_session(SESSION_ID, &directory, None);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert_eq!(journal.session_id(), None);
    fs::remove_dir_all(&parent)?;
    Ok(())
}

#[test]
fn test_journal_begin_attributes_per_call_task_over_client_task() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("attribute")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));
    journal.begin_session(SESSION_ID, &directory, None)?;

    // Act
    let ticket = journal
        .begin("action-1", &client, "list_apps", Some(TASK_B))?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_eq!(ticket.action_id(), "action-1");
    assert_eq!(ticket.recording_id(), SESSION_ID);
    assert_eq!(lines[1]["phase"], json!("accepted"));
    assert_eq!(lines[1]["task_id"], json!(TASK_B));
    assert_eq!(lines[1]["client_task_id"], json!(TASK_A));
    assert_eq!(lines[1]["tool"], json!("list_apps"));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_begin_uses_bound_task_when_per_call_is_absent() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("bound")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));
    journal.begin_session(SESSION_ID, &directory, None)?;

    // Act
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_eq!(ticket.action_id(), "action-1");
    assert_eq!(lines[1]["task_id"], json!(TASK_A));
    assert_eq!(lines[1]["client_task_id"], json!(TASK_A));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_begin_without_task_omits_task_fields() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("no-task")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;

    // Act
    journal.begin("action-1", &client, "list_apps", None)?;
    journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_eq!(lines[1].get("task_id"), None);
    assert_eq!(lines[1].get("client_task_id"), None);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_queued_items_cap_boundary_drops_and_counts() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("items")?;
    let mut journal = ActionJournal::new(JournalCaps {
        max_queued_items: 1,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 4,
    });
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;

    // Act
    let ticket = journal.begin("action-1", &client, "list_apps", None)?;
    let drop_count = journal.dropped_count(DropReason::QueuedItems);
    let written = journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_ne!(ticket, None);
    assert_eq!(drop_count, 1);
    assert_eq!(written, 1);
    assert_eq!(lines.len(), 1);
    assert_eq!(journal.dropped_count(DropReason::QueuedItems), 1);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_queued_items_zero_cap_drops_every_record() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("zero-items")?;
    let mut journal = ActionJournal::new(JournalCaps {
        max_queued_items: 0,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 4,
    });

    // Act
    journal.begin_session(SESSION_ID, &directory, None)?;
    let written = journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_eq!(written, 0);
    assert!(lines.is_empty());
    assert_eq!(journal.dropped_count(DropReason::QueuedItems), 1);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_queued_bytes_cap_boundary_drops_and_counts() -> Result<(), TestError> {
    // Arrange: measure the exact first row length.
    let reference = create_directory("bytes-reference")?;
    let mut reference_journal = ActionJournal::new(default_caps());
    reference_journal.begin_session(SESSION_ID, &reference, None)?;
    reference_journal.drain()?;
    let first_row_bytes = fs::read(reference.join(FILENAME))?.len();
    let directory = create_directory("bytes")?;
    let mut journal = ActionJournal::new(JournalCaps {
        max_queued_items: 10,
        max_queued_bytes: first_row_bytes,
        max_pending_actions: 4,
    });
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;
    let dropped_at_boundary = journal.dropped_count(DropReason::QueuedBytes);

    // Act
    let ticket = journal.begin("action-1", &client, "list_apps", None)?;
    let written = journal.drain()?;

    // Assert
    assert_eq!(dropped_at_boundary, 0);
    assert_ne!(ticket, None);
    assert_eq!(written, 1);
    assert_eq!(journal.dropped_count(DropReason::QueuedBytes), 1);
    assert_eq!(journal.dropped_count(DropReason::QueuedItems), 0);
    fs::remove_dir_all(&reference)?;
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_pending_actions_cap_boundary_drops_and_frees() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("pending")?;
    let mut journal = ActionJournal::new(JournalCaps {
        max_queued_items: 10,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 1,
    });
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;
    let first = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("first ticket"))?;

    // Act
    let over_cap = journal.begin("action-2", &client, "list_apps", None)?;
    journal.finish(&first, ActionOutcome::Ok)?;
    let after_finish = journal.begin("action-2", &client, "list_apps", None)?;
    journal.drain()?;
    let lines = read_lines(&directory)?;

    // Assert
    assert_eq!(over_cap, None);
    assert_eq!(journal.dropped_count(DropReason::PendingActions), 1);
    assert_ne!(after_finish, None);
    let phases: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["phase"].as_str())
        .collect();
    assert_eq!(
        phases,
        vec!["session_begin", "accepted", "finished", "accepted"]
    );
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_started_and_finish_emit_phases_in_order() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("phases")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));
    journal.begin_session(SESSION_ID, &directory, None)?;
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;

    // Act
    journal.started(&ticket)?;
    journal.finish(&ticket, ActionOutcome::Error)?;
    let ended = journal.end_session(SESSION_ID, false)?;
    let lines = read_lines(&directory)?;

    // Assert
    assert!(ended);
    let phases: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["phase"].as_str())
        .collect();
    assert_eq!(
        phases,
        vec![
            "session_begin",
            "accepted",
            "started",
            "finished",
            "session_end"
        ]
    );
    assert_eq!(lines[3]["outcome"], json!("error"));
    assert_eq!(lines[4]["discard"], json!(false));
    assert_eq!(journal.session_id(), None);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_started_without_matching_session_returns_invalid_session() -> Result<(), TestError>
{
    // Arrange
    let directory = create_directory("started-mismatch")?;
    let mut journal = ActionJournal::new(default_caps());
    let ticket = Ticket::new(SESSION_ID, "action-1");

    // Act
    let result = journal.started(&ticket);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_started_with_unknown_ticket_returns_invalid_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("started-unknown")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    let ticket = Ticket::new(SESSION_ID, "action-missing");

    // Act
    let result = journal.started(&ticket);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_finish_wrong_recording_returns_invalid_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("finish-mismatch")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    let ticket = Ticket::new(OTHER_SESSION_ID, "action-1");

    // Act
    let result = journal.finish(&ticket, ActionOutcome::Ok);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_finish_twice_returns_invalid_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("finish-twice")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    journal.finish(&ticket, ActionOutcome::Ok)?;

    // Act
    let again = journal.finish(&ticket, ActionOutcome::Ok);

    // Assert
    assert_eq!(again, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_started_after_finish_returns_invalid_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("started-finished")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    journal.finish(&ticket, ActionOutcome::Ok)?;

    // Act
    let result = journal.started(&ticket);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_drain_empty_returns_zero() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("empty-drain")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    journal.drain()?;

    // Act
    let written = journal.drain()?;

    // Assert
    assert_eq!(written, 0);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_drain_without_session_returns_zero() -> Result<(), TestError> {
    // Arrange
    let mut journal = ActionJournal::new(default_caps());

    // Act
    let written = journal.drain()?;

    // Assert
    assert_eq!(written, 0);
    Ok(())
}

#[test]
fn test_journal_drain_write_failure_keeps_queue_and_returns_write_failure() -> Result<(), TestError>
{
    // Arrange
    let directory = create_directory("drain-failure")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    fs::remove_dir_all(&directory)?;

    // Act
    let failed = journal.drain();
    fs::create_dir_all(&directory)?;
    let written = journal.drain()?;

    // Assert
    assert_eq!(failed, Err(RecordingError::WriteFailure));
    assert_eq!(written, 1);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_end_session_unknown_or_wrong_returns_false() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("end-unknown")?;
    let mut journal = ActionJournal::new(default_caps());

    // Act
    let without_session = journal.end_session(SESSION_ID, false)?;
    journal.begin_session(SESSION_ID, &directory, None)?;
    let wrong_session = journal.end_session(OTHER_SESSION_ID, false)?;

    // Assert
    assert!(!without_session);
    assert!(!wrong_session);
    assert_eq!(journal.session_id(), Some(SESSION_ID));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_end_session_discard_removes_file_and_ends_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("discard")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    journal.drain()?;

    // Act
    let ended = journal.end_session(SESSION_ID, true)?;

    // Assert
    assert!(ended);
    assert!(!directory.join(FILENAME).exists());
    assert_eq!(journal.session_id(), None);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_end_session_discard_absent_file_still_ends_session() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("discard-absent")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    fs::remove_file(directory.join(FILENAME))?;

    // Act
    let ended = journal.end_session(SESSION_ID, true)?;

    // Assert
    assert!(ended);
    assert_eq!(journal.session_id(), None);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn test_journal_end_session_drain_failure_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("end-failure")?;
    let mut journal = ActionJournal::new(default_caps());
    journal.begin_session(SESSION_ID, &directory, None)?;
    fs::remove_dir_all(&directory)?;

    // Act
    let result = journal.end_session(SESSION_ID, false);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert_eq!(journal.session_id(), Some(SESSION_ID));
    Ok(())
}

#[test]
fn test_journal_drain_failure_preserves_file_and_retry_writes_once() -> Result<(), TestError> {
    // Arrange
    let directory = create_directory("drain-no-duplicate")?;
    let mut journal = ActionJournal::new(default_caps());
    let client = RecordedActionClient::new(None);
    journal.begin_session(SESSION_ID, &directory, None)?;
    journal.drain()?;
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    journal.finish(&ticket, ActionOutcome::Ok)?;
    let temp = journal_temp_path(&directory.join(FILENAME))?;
    fs::create_dir_all(&temp)?;

    // Act
    let failed = journal.drain();
    let lines_after_failure = read_lines(&directory)?;
    fs::remove_dir_all(&temp)?;
    let written = journal.drain()?;
    let lines_after_retry = read_lines(&directory)?;

    // Assert
    assert_eq!(failed, Err(RecordingError::WriteFailure));
    assert_eq!(lines_after_failure.len(), 1);
    assert_eq!(lines_after_failure[0]["phase"], json!("session_begin"));
    assert_eq!(written, 2);
    let phases: Vec<&str> = lines_after_retry
        .iter()
        .filter_map(|line| line["phase"].as_str())
        .collect();
    assert_eq!(phases, vec!["session_begin", "accepted", "finished"]);
    fs::remove_dir_all(&directory)?;
    Ok(())
}
