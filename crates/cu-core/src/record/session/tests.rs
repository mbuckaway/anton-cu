// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the per-session lock, session directory and session record.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::{
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta, create_session_directory,
    session_directory,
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
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only: true,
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
            "suppressed_event_count": 0,
            "suppressed_event_counts": {},
            "task_only": true,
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
