// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the per-session lock, session directory and session record.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::{
    CONSENT_SOURCE_ADMIN, END_REASON_INTERRUPTED, END_REASON_STOPPED, EVENTS_FILE, ProcessShutdown,
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta, SuppressionCounts,
    create_session_directory, discard_session, finalise_session, finalise_session_with_suppression,
    meta_temp_path, recover_interrupted_sessions, session_directory,
};
use crate::error::RecordingError;
use crate::paths::{FILE_MODE, ROOT_MODE};
use crate::record::normalise::SuppressionReason;

fn temp_root(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-record-session-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn sample_meta() -> SessionMeta {
    SessionMeta {
        id: "s1".to_owned(),
        started_at_ms: 123,
        ended_at_ms: None,
        end_reason: None,
        events_path: EVENTS_FILE.to_owned(),
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only: true,
        consent_source: CONSENT_SOURCE_ADMIN.to_owned(),
    }
}

#[test]
fn test_session_session_directory_accepts_single_normal_component()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let directory = session_directory(&root, "s1")?;

    // Assert
    assert_eq!(directory, root.join("s1"));
    Ok(())
}

#[test]
fn test_session_session_directory_rejects_parent_component() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let result = session_directory(&root, "../escape");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
}

#[test]
fn test_session_session_directory_rejects_nested_path() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let result = session_directory(&root, "a/b");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
}

#[test]
fn test_session_session_directory_rejects_cur_dir() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let result = session_directory(&root, ".");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
}

#[test]
fn test_session_session_directory_rejects_empty_id() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let result = session_directory(&root, "");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
}

#[test]
fn test_session_session_directory_rejects_trailing_separator() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");

    // Act
    let result = session_directory(&root, "s1/");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
}

#[test]
fn test_session_create_session_directory_creates_0700() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("create");
    let session_id = "11111111-1111-4111-8111-111111111111";

    // Act
    let directory = create_session_directory(&root, session_id)?;

    // Assert
    assert_eq!(directory, root.join(session_id));
    assert_eq!(
        fs::metadata(&directory)?.permissions().mode() & 0o777,
        ROOT_MODE
    );
    assert_eq!(fs::metadata(&root)?.permissions().mode() & 0o777, ROOT_MODE);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_create_session_directory_existing_returns_session_busy()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("existing");
    let directory = create_session_directory(&root, "s1")?;

    // Act
    let second = create_session_directory(&root, "s1");

    // Assert
    assert_eq!(second, Err(RecordingError::SessionBusy));
    assert!(directory.is_dir());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_create_session_directory_root_is_file_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("root-file");
    fs::write(&root, b"x")?;

    // Act
    let result = create_session_directory(&root, "s1");

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_file(&root)?;
    Ok(())
}

#[test]
fn test_session_create_session_directory_traversal_returns_traversal() {
    // Arrange
    let root = temp_root("traversal");

    // Act
    let result = create_session_directory(&root, "../escape");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
    assert!(!root.exists());
}

#[test]
fn test_session_meta_write_to_writes_json_0600() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("meta");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_META_FILE);

    // Act
    sample_meta().write_to(&path)?;

    // Assert
    let value: Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert_eq!(
        value,
        json!({
            "id": "s1",
            "started_at_ms": 123,
            "events_path": "events.jsonl",
            "suppressed_event_count": 0,
            "suppressed_event_counts": {},
            "task_only": true,
            "consent_source": "admin",
        })
    );
    assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, FILE_MODE);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_meta_deserializes_without_suppressed_counts()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let json = r#"{"id":"s1","started_at_ms":123,"task_only":true}"#;

    // Act
    let meta: SessionMeta = serde_json::from_str(json)?;

    // Assert
    assert_eq!(meta, sample_meta());
    Ok(())
}

#[test]
fn test_session_meta_record_suppression_increments_total_and_reason() {
    // Arrange
    let mut meta = sample_meta();

    // Act
    meta.record_suppression(SuppressionReason::RepeatedKey);
    meta.record_suppression(SuppressionReason::RepeatedKey);
    meta.record_suppression(SuppressionReason::DuplicateClick);

    // Assert
    assert_eq!(meta.suppressed_event_count, 3);
    assert_eq!(meta.suppressed_event_counts.get("repeated_key"), Some(&2));
    assert_eq!(
        meta.suppressed_event_counts.get("duplicate_click"),
        Some(&1)
    );
}

#[test]
fn test_session_meta_record_suppression_saturates_at_max() {
    // Arrange
    let mut meta = sample_meta();
    meta.suppressed_event_count = u64::MAX;
    meta.suppressed_event_counts
        .insert("repeated_key".to_owned(), u64::MAX);

    // Act
    meta.record_suppression(SuppressionReason::RepeatedKey);

    // Assert
    assert_eq!(meta.suppressed_event_count, u64::MAX);
    assert_eq!(
        meta.suppressed_event_counts.get("repeated_key"),
        Some(&u64::MAX)
    );
}

#[test]
fn test_session_meta_write_to_persists_suppressed_counts() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("meta-counts");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_META_FILE);
    let mut meta = sample_meta();
    meta.record_suppression(SuppressionReason::SelectionReemission);

    // Act
    meta.write_to(&path)?;
    let value: Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(value["suppressed_event_count"], json!(1));
    assert_eq!(
        value["suppressed_event_counts"],
        json!({"selection_reemission": 1})
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_meta_write_to_missing_parent_returns_write_failure() {
    // Arrange
    let root = temp_root("meta-missing");
    let path = root.join(SESSION_META_FILE);

    // Act
    let result = sample_meta().write_to(&path);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

#[test]
fn test_session_lock_try_acquire_returns_some_when_free() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("lock-free");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_LOCK_FILE);

    // Act
    let lock = SessionLock::try_acquire(&path)?
        .ok_or_else(|| io::Error::other("the lock must be acquired"))?;

    // Assert
    assert_eq!(lock.path(), path.as_path());
    assert!(path.exists());
    drop(lock);
    assert!(!path.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_lock_try_acquire_returns_none_when_held() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("lock-held");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_LOCK_FILE);
    let first = SessionLock::try_acquire(&path)?
        .ok_or_else(|| io::Error::other("the first lock must be acquired"))?;

    // Act
    let second = SessionLock::try_acquire(&path)?;

    // Assert
    assert_eq!(second, None);
    drop(first);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_lock_drop_releases_for_reacquire() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("lock-release");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_LOCK_FILE);
    let first = SessionLock::try_acquire(&path)?
        .ok_or_else(|| io::Error::other("the first lock must be acquired"))?;

    // Act
    drop(first);
    let second = SessionLock::try_acquire(&path)?
        .ok_or_else(|| io::Error::other("the second lock must be acquired"))?;

    // Assert
    assert_eq!(second.path(), path.as_path());
    drop(second);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_lock_try_acquire_missing_parent_returns_write_failure() {
    // Arrange
    let root = temp_root("lock-missing-parent");
    let path = root.join(SESSION_LOCK_FILE);

    // Act
    let result = SessionLock::try_acquire(&path);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

fn seed_session(
    root: &std::path::Path,
    session_id: &str,
    meta: &SessionMeta,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let directory = root.join(session_id);
    fs::create_dir_all(&directory)?;
    meta.write_to(&directory.join(SESSION_META_FILE))?;
    Ok(directory)
}

#[test]
fn test_session_meta_started_initialises_open_record() {
    // Act
    let meta = SessionMeta::started("s1", 123, true, CONSENT_SOURCE_ADMIN);

    // Assert
    assert_eq!(meta, sample_meta());
    assert!(!meta.is_complete());
}

#[test]
fn test_session_meta_finalise_sets_end_fields_and_completes() {
    // Arrange
    let mut meta = sample_meta();

    // Act
    meta.finalise(456, END_REASON_STOPPED);

    // Assert
    assert_eq!(meta.ended_at_ms, Some(456));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert!(meta.is_complete());
}

#[test]
fn test_session_meta_is_complete_requires_end_time_and_reason() {
    // Arrange
    let mut meta = sample_meta();
    let open = meta.is_complete();
    meta.ended_at_ms = Some(456);
    let only_end_time = meta.is_complete();
    meta.ended_at_ms = None;
    meta.end_reason = Some(END_REASON_STOPPED.to_owned());
    let only_reason = meta.is_complete();
    meta.ended_at_ms = Some(456);

    // Act
    let both = meta.is_complete();

    // Assert
    assert_eq!(
        (open, only_end_time, only_reason, both),
        (false, false, false, true)
    );
}

#[test]
fn test_session_meta_write_to_serialises_end_fields_when_finalised()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("meta-finalised");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_META_FILE);
    let mut meta = sample_meta();
    meta.finalise(456, END_REASON_STOPPED);

    // Act
    meta.write_to(&path)?;
    let value: Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(value["ended_at_ms"], json!(456));
    assert_eq!(value["end_reason"], json!(END_REASON_STOPPED));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_writes_end_fields() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise");
    let directory = seed_session(&root, "s1", &sample_meta())?;

    // Act
    let meta = finalise_session(&root, "s1", 999, END_REASON_STOPPED)?;
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(meta.ended_at_ms, Some(999));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert_eq!(stored, meta);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_missing_meta_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-missing");
    fs::create_dir_all(&root)?;

    // Act
    let result = finalise_session(&root, "missing", 1, END_REASON_STOPPED);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_invalid_meta_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-invalid");
    let directory = root.join("s1");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join(SESSION_META_FILE), b"not json")?;

    // Act
    let result = finalise_session(&root, "s1", 1, END_REASON_STOPPED);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_meta_is_directory_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-dir");
    fs::create_dir_all(root.join("s1").join(SESSION_META_FILE))?;

    // Act
    let result = finalise_session(&root, "s1", 1, END_REASON_STOPPED);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_marks_unfinished_sorted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover");
    let mut second = sample_meta();
    second.id = "b2".to_owned();
    let mut first = sample_meta();
    first.id = "a1".to_owned();
    second.task_only = false;
    first.task_only = false;
    let mut complete = sample_meta();
    complete.id = "c3".to_owned();
    complete.task_only = false;
    complete.finalise(500, END_REASON_STOPPED);
    let mut scoped = sample_meta();
    scoped.id = "d4".to_owned();
    scoped.task_only = true;
    seed_session(&root, "b2", &second)?;
    seed_session(&root, "a1", &first)?;
    seed_session(&root, "c3", &complete)?;
    seed_session(&root, "d4", &scoped)?;

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;
    let again = recover_interrupted_sessions(false, &root)?;

    // Assert
    let ids: Vec<&str> = recovered.iter().map(|meta| meta.id.as_str()).collect();
    assert_eq!(ids, vec!["a1", "b2"]);
    assert_eq!(again, Vec::<SessionMeta>::new());
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(root.join("a1").join(SESSION_META_FILE))?)?;
    assert_eq!(stored.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert_eq!(stored.ended_at_ms, None);
    assert!(!stored.is_complete());
    let untouched: SessionMeta =
        serde_json::from_slice(&fs::read(root.join("d4").join(SESSION_META_FILE))?)?;
    assert_eq!(untouched.end_reason, None);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_skips_already_interrupted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-already");
    let mut meta = sample_meta();
    meta.task_only = false;
    meta.end_reason = Some(END_REASON_INTERRUPTED.to_owned());
    seed_session(&root, "s1", &meta)?;

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    assert_eq!(recovered, Vec::<SessionMeta>::new());
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(root.join("s1").join(SESSION_META_FILE))?)?;
    assert_eq!(stored, meta);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_task_only_scope() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-scope");
    let mut scoped = sample_meta();
    scoped.id = "t1".to_owned();
    scoped.task_only = true;
    let mut global = sample_meta();
    global.id = "n1".to_owned();
    global.task_only = false;
    seed_session(&root, "t1", &scoped)?;
    seed_session(&root, "n1", &global)?;

    // Act
    let scoped_recovered = recover_interrupted_sessions(true, &root)?;
    let global_recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    let scoped_ids: Vec<&str> = scoped_recovered.iter().map(|m| m.id.as_str()).collect();
    let global_ids: Vec<&str> = global_recovered.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(scoped_ids, vec!["t1"]);
    assert_eq!(global_ids, vec!["n1"]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_missing_root_returns_empty()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-missing");

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    assert_eq!(recovered, Vec::<SessionMeta>::new());
    Ok(())
}

#[test]
fn test_session_recover_interrupted_root_file_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-root-file");
    fs::write(&root, b"x")?;

    // Act
    let result = recover_interrupted_sessions(false, &root);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_file(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_skips_non_directory_and_missing_meta()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-skip");
    fs::create_dir_all(&root)?;
    fs::write(root.join("plain-file"), b"x")?;
    fs::create_dir_all(root.join("empty-session"))?;

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    assert_eq!(recovered, Vec::<SessionMeta>::new());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_invalid_meta_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-invalid");
    let directory = root.join("s1");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join(SESSION_META_FILE), b"not json")?;

    // Act
    let result = recover_interrupted_sessions(false, &root);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_partial_end_keeps_end_time()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("recover-partial");
    let mut meta = sample_meta();
    meta.task_only = false;
    meta.ended_at_ms = Some(500);
    seed_session(&root, "s1", &meta)?;

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    let ids: Vec<&str> = recovered.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, vec!["s1"]);
    assert_eq!(recovered[0].ended_at_ms, Some(500));
    assert_eq!(
        recovered[0].end_reason.as_deref(),
        Some(END_REASON_INTERRUPTED)
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_discard_session_removes_directory() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("discard");
    let directory = seed_session(&root, "s1", &sample_meta())?;

    // Act
    discard_session(&root, "s1")?;

    // Assert
    assert!(!directory.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_discard_session_missing_directory_is_ok() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("discard-missing");
    fs::create_dir_all(&root)?;

    // Act
    discard_session(&root, "s1")?;

    // Assert
    assert!(root.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_discard_session_traversal_returns_traversal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("discard-traversal");

    // Act
    let result = discard_session(&root, "../escape");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
    Ok(())
}

#[test]
fn test_session_discard_session_file_path_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("discard-file");
    fs::create_dir_all(&root)?;
    fs::write(root.join("s1"), b"x")?;

    // Act
    let result = discard_session(&root, "s1");

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_process_shutdown_runs_cleanup_once() {
    // Arrange
    let mut shutdown = ProcessShutdown::default();
    let calls = Cell::new(0_u32);

    // Act
    let first = shutdown.finish(|| calls.set(calls.get() + 1));
    let second = shutdown.finish(|| calls.set(calls.get() + 1));

    // Assert
    assert_eq!((first, second), (true, false));
    assert_eq!(calls.get(), 1);
    assert!(shutdown.is_finished());
}

#[test]
fn test_session_meta_write_to_replaces_existing_atomically_without_temp()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("meta-atomic-replace");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_META_FILE);
    sample_meta().write_to(&path)?;
    let mut replacement = sample_meta();
    replacement.started_at_ms = 999;

    // Act
    replacement.write_to(&path)?;
    let stored: SessionMeta = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(stored, replacement);
    assert!(!meta_temp_path(&path)?.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_meta_write_to_rename_failure_cleans_temp() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("meta-atomic-rename-failure");
    fs::create_dir_all(&root)?;
    let path = root.join(SESSION_META_FILE);
    fs::create_dir(&path)?;

    // Act
    let result = sample_meta().write_to(&path);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(!meta_temp_path(&path)?.exists());
    assert!(path.is_dir());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_leaves_no_temp_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-atomic");
    let directory = seed_session(&root, "s1", &sample_meta())?;

    // Act
    let meta = finalise_session(&root, "s1", 999, END_REASON_STOPPED)?;
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(stored, meta);
    assert!(!meta_temp_path(&directory.join(SESSION_META_FILE))?.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_recover_interrupted_leaves_no_temp_file() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("recover-atomic");
    let mut meta = sample_meta();
    meta.task_only = false;
    let directory = seed_session(&root, "s1", &meta)?;

    // Act
    let recovered = recover_interrupted_sessions(false, &root)?;

    // Assert
    assert_eq!(recovered.len(), 1);
    assert!(!meta_temp_path(&directory.join(SESSION_META_FILE))?.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_with_suppression_writes_counts()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-counts");
    let directory = seed_session(&root, "s1", &sample_meta())?;
    let counts = SuppressionCounts {
        total: 3,
        by_reason: BTreeMap::from([
            ("repeated_key".to_owned(), 2),
            ("application_excluded".to_owned(), 1),
        ]),
    };

    // Act
    let meta = finalise_session_with_suppression(&root, "s1", 999, END_REASON_STOPPED, &counts)?;
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(meta.suppressed_event_count, 3);
    assert_eq!(meta.suppressed_event_counts, counts.by_reason);
    assert_eq!(stored, meta);
    assert_eq!(stored.ended_at_ms, Some(999));
    assert!(!meta_temp_path(&directory.join(SESSION_META_FILE))?.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_session_finalise_session_with_suppression_missing_meta_is_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("finalise-counts-missing");
    fs::create_dir_all(&root)?;
    let counts = SuppressionCounts::default();

    // Act
    let result =
        finalise_session_with_suppression(&root, "missing", 1, END_REASON_STOPPED, &counts);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    fs::remove_dir_all(&root)?;
    Ok(())
}
