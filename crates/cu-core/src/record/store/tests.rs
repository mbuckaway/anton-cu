// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording storage (RT81).

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    EVENTS_FILE, JSONLStore, RecordingService, SessionStore, TASK_SCOPE_DIR, meta_temp_path,
};
use crate::error::RecordingError;
use crate::paths::{FILE_MODE, ROOT_MODE};
use crate::record::event::{EventKind, EventProjector, EventSource, PersistedEvent, RecordedEvent};
use crate::record::redact::Redactor;
use crate::record::session::{
    CONSENT_SOURCE_ADMIN, SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta,
};

type TestError = Box<dyn std::error::Error>;

const SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn temp_root(label: &str) -> PathBuf {
    let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-record-store-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn sample_event(timestamp_ms: i64, key: &str) -> RecordedEvent {
    let mut event = RecordedEvent::new(EventKind::KeyDown, EventSource::EventTap, timestamp_ms);
    event.key = Some(key.to_owned());
    event
}

fn sample_meta(session_id: &str) -> SessionMeta {
    SessionMeta::started(session_id, 1_700_000_000_000, false, CONSENT_SOURCE_ADMIN)
}

fn file_mode(path: &Path) -> Result<u32, TestError> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

fn assert_paths_traverse(store: &SessionStore, session_id: &str) {
    assert_eq!(store.directory(session_id), Err(RecordingError::Traversal));
    assert_eq!(store.events_url(session_id), Err(RecordingError::Traversal));
    assert_eq!(store.meta_url(session_id), Err(RecordingError::Traversal));
    assert_eq!(store.lock_url(session_id), Err(RecordingError::Traversal));
}

fn assert_read_all_ids(jsonl: &JSONLStore, expected: &[&str]) -> Result<(), TestError> {
    let events = jsonl.read_all()?;
    let ids = events
        .iter()
        .map(|event| event.id.clone())
        .collect::<Vec<_>>();
    let expected = expected
        .iter()
        .map(|id| (*id).to_owned())
        .collect::<Vec<_>>();
    assert_eq!(ids, expected);
    Ok(())
}

#[test]
fn rec13_storage_root_anton_cu() -> Result<(), TestError> {
    // Arrange
    let home = PathBuf::from("/Users/example");
    let default_root = SessionStore::default_root(|_| None, &home);
    let root = temp_root("rec13");
    let store = SessionStore::new(&root);
    let meta = sample_meta(SESSION_ID);
    store.write_meta(&meta)?;
    let events_url = store.events_url(SESSION_ID)?;
    JSONLStore::new(&events_url).append(sample_event(1, "a"))?;
    let escape_name = format!("escape-{}", std::process::id());
    let escape_id = format!("../{escape_name}");
    let escape_meta = SessionMeta {
        id: escape_id.clone(),
        ..meta.clone()
    };

    // Act
    let directory = store.directory(SESSION_ID)?;
    let meta_url = store.meta_url(SESSION_ID)?;
    let lock_url = store.lock_url(SESSION_ID)?;
    let traversal = store.write_meta(&escape_meta);
    let directory_traversal = store.directory(&escape_id);
    let lock = SessionLock::try_acquire(&lock_url)?
        .ok_or_else(|| io::Error::other("the new lock file must be acquired"))?;

    // Assert
    assert_eq!(
        default_root,
        home.join("Library")
            .join("Application Support")
            .join("AntonCU")
            .join("recordings")
    );
    assert_eq!(EVENTS_FILE, "events.jsonl");
    assert_eq!(SESSION_META_FILE, "session.json");
    assert_eq!(ROOT_MODE, 0o700);
    assert_eq!(FILE_MODE, 0o600);
    assert_eq!(file_mode(&root)?, ROOT_MODE);
    assert_eq!(file_mode(&directory)?, ROOT_MODE);
    assert_eq!(file_mode(&events_url)?, FILE_MODE);
    assert_eq!(file_mode(&meta_url)?, FILE_MODE);
    assert_eq!(events_url.file_name(), Some(OsStr::new("events.jsonl")));
    assert_eq!(meta_url.file_name(), Some(OsStr::new("session.json")));
    assert_eq!(lock_url.file_name(), Some(OsStr::new(SESSION_LOCK_FILE)));
    assert_eq!(lock.path(), lock_url.as_path());
    let original_root = ["kimi", "record", "replay"].join("-");
    assert!(!default_root.to_string_lossy().contains(&original_root));
    assert_eq!(traversal, Err(RecordingError::Traversal));
    assert_eq!(directory_traversal, Err(RecordingError::Traversal));
    assert!(!root.join("..").join(&escape_name).exists());
    drop(lock);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_default_root_uses_state_override() -> Result<(), TestError> {
    // Arrange
    let home = PathBuf::from("/Users/example");
    let override_root = PathBuf::from("/tmp/anton-cu-state-override");

    // Act
    let root =
        SessionStore::default_root(|_| Some("/tmp/anton-cu-state-override".to_owned()), &home);

    // Assert
    assert_eq!(root, override_root.join(crate::record::RECORDINGS_DIR));
    Ok(())
}

#[test]
fn test_store_scoped_root_uses_task_directory() {
    // Arrange
    let root = PathBuf::from("/tmp/recordings");
    let store = SessionStore::new(&root);

    // Act
    let task_store = store.scoped(true);
    let plain_store = store.scoped(false);

    // Assert
    assert_eq!(store.root(), root.as_path());
    assert_eq!(task_store.root(), root.join(TASK_SCOPE_DIR).as_path());
    assert_eq!(TASK_SCOPE_DIR, ".task-recordings");
    assert_eq!(plain_store.root(), root.as_path());
}

#[test]
fn test_store_paths_reject_traversal() {
    // Arrange
    let store = SessionStore::new(PathBuf::from("/tmp/recordings"));

    // Act and Assert
    assert_paths_traverse(&store, "../escape");
    assert_paths_traverse(&store, "a/b");
    assert_paths_traverse(&store, ".");
    assert_paths_traverse(&store, "");
    assert_paths_traverse(&store, "s1/");
}

#[test]
fn test_store_write_meta_creates_directory_and_round_trips() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-roundtrip");
    let store = SessionStore::new(&root);
    let meta = sample_meta("s1");

    // Act
    store.write_meta(&meta)?;
    let directory = store.directory("s1")?;
    let meta_url = store.meta_url("s1")?;
    let read = store.read_meta("s1")?;

    // Assert
    assert_eq!(read, Some(meta));
    assert_eq!(file_mode(&root)?, ROOT_MODE);
    assert_eq!(file_mode(&directory)?, ROOT_MODE);
    assert_eq!(file_mode(&meta_url)?, FILE_MODE);
    assert!(!meta_temp_path(&directory).exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_replaces_existing_meta_without_leaving_temp() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-replace");
    let store = SessionStore::new(&root);
    let first = sample_meta("s1");
    store.write_meta(&first)?;
    let directory = store.directory("s1")?;
    let replacement = SessionMeta {
        started_at_ms: 42,
        ..first
    };

    // Act
    store.write_meta(&replacement)?;
    let read = store.read_meta("s1")?;

    // Assert
    assert_eq!(read, Some(replacement));
    assert!(!meta_temp_path(&directory).exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_rename_failure_cleans_temp() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-rename-failure");
    let store = SessionStore::new(&root);
    let directory = store.directory("s1")?;
    fs::create_dir_all(&directory)?;
    let meta_url = store.meta_url("s1")?;
    fs::create_dir(&meta_url)?;

    // Act
    let result = store.write_meta(&sample_meta("s1"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(!meta_temp_path(&directory).exists());
    assert!(meta_url.is_dir());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_temp_open_failure_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-temp-open-failure");
    let store = SessionStore::new(&root);
    let directory = store.directory("s1")?;
    fs::create_dir_all(&directory)?;
    fs::create_dir(meta_temp_path(&directory))?;

    // Act
    let result = store.write_meta(&sample_meta("s1"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(!store.meta_url("s1")?.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_existing_file_at_session_path_returns_write_failure()
-> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-file-at-session");
    let store = SessionStore::new(&root);
    fs::create_dir_all(&root)?;
    fs::write(root.join("s1"), b"not a directory")?;

    // Act
    let result = store.write_meta(&sample_meta("s1"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(root.join("s1").is_file());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_root_is_file_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-root-file");
    fs::write(&root, b"not a directory")?;
    let store = SessionStore::new(&root);

    // Act
    let result = store.write_meta(&sample_meta("s1"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_file(&root)?;
    Ok(())
}

#[test]
fn test_store_write_meta_traversal_returns_traversal() {
    // Arrange
    let root = temp_root("meta-traversal");
    let store = SessionStore::new(&root);

    // Act
    let result = store.write_meta(&sample_meta("../escape"));

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
    assert!(!root.exists());
}

#[test]
fn test_store_read_meta_missing_returns_none() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-missing");
    let store = SessionStore::new(&root);

    // Act
    let result = store.read_meta("s1")?;

    // Assert
    assert_eq!(result, None);
    Ok(())
}

#[test]
fn test_store_read_meta_malformed_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-malformed");
    let store = SessionStore::new(&root);
    let directory = store.directory("s1")?;
    fs::create_dir_all(&directory)?;
    fs::write(store.meta_url("s1")?, b"not json")?;

    // Act
    let result = store.read_meta("s1");

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_read_meta_directory_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("meta-directory");
    let store = SessionStore::new(&root);
    let directory = store.directory("s1")?;
    fs::create_dir_all(store.meta_url("s1")?)?;

    // Act
    let result = store.read_meta("s1");

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(directory.is_dir());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_all_metas_missing_root_returns_empty() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("all-metas-missing");
    let store = SessionStore::new(&root);

    // Act
    let metas = store.all_metas()?;

    // Assert
    assert_eq!(metas, Vec::<SessionMeta>::new());
    Ok(())
}

#[test]
fn test_store_all_metas_skips_non_sessions_and_sorts() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("all-metas-sort");
    fs::create_dir_all(&root)?;
    let store = SessionStore::new(&root);
    let second = sample_meta("s2");
    let first = sample_meta("s1");
    store.write_meta(&second)?;
    store.write_meta(&first)?;
    fs::create_dir(root.join("nometa"))?;
    fs::write(root.join("note.txt"), b"x")?;

    // Act
    let metas = store.all_metas()?;

    // Assert
    assert_eq!(metas, vec![first, second]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_all_metas_propagates_malformed_meta() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("all-metas-malformed");
    let store = SessionStore::new(&root);
    let directory = store.directory("bad")?;
    fs::create_dir_all(&directory)?;
    fs::write(store.meta_url("bad")?, b"not json")?;

    // Act
    let result = store.all_metas();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_all_metas_root_is_file_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("all-metas-root-file");
    fs::write(&root, b"not a directory")?;
    let store = SessionStore::new(&root);

    // Act
    let result = store.all_metas();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_file(&root)?;
    Ok(())
}

#[test]
fn test_store_all_metas_scopes_task_recordings() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("all-metas-scoped");
    let store = SessionStore::new(&root);
    let task_store = store.scoped(true);
    let meta = sample_meta("task-1");
    task_store.write_meta(&meta)?;

    // Act
    let root_metas = store.all_metas()?;
    let task_metas = task_store.all_metas()?;

    // Assert
    assert_eq!(root_metas, Vec::<SessionMeta>::new());
    assert_eq!(task_metas, vec![meta]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_url_returns_constructed_path() {
    // Arrange
    let path = PathBuf::from("/tmp/recordings/s1/events.jsonl");

    // Act
    let store = JSONLStore::new(&path);

    // Assert
    assert_eq!(store.url(), path.as_path());
}

#[test]
fn test_store_jsonl_append_returns_row_offsets_and_round_trips() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-append");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    let first = sample_event(10_000, "a");
    let second = sample_event(10_001, "b");

    // Act
    let first_offset = store.append(first.clone())?;
    let first_len = fs::metadata(&path)?.len();
    let second_offset = store.append(second.clone())?;
    let bytes = fs::read(&path)?;
    let tail = bytes
        .get(second_offset as usize..)
        .ok_or_else(|| io::Error::other("the append offset is past the file end"))?;
    let line = tail
        .split(|byte| *byte == b'\n')
        .next()
        .ok_or_else(|| io::Error::other("the appended row has no line"))?;
    let row: PersistedEvent = serde_json::from_slice(line)?;

    // Assert
    assert_eq!(first_offset, 0);
    assert_eq!(second_offset, first_len);
    assert_eq!(row.schema_version, 2);
    assert_eq!(row.id, second.id);
    assert_eq!(row.timestamp, "10001");
    assert_eq!(file_mode(&path)?, FILE_MODE);
    assert_read_all_ids(&store, &[&first.id, &second.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_append_missing_parent_returns_write_failure() {
    // Arrange
    let path = temp_root("jsonl-missing-parent").join(EVENTS_FILE);
    let store = JSONLStore::new(&path);

    // Act
    let result = store.append(sample_event(1, "a"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

#[test]
fn test_store_jsonl_read_all_missing_file_returns_empty() -> Result<(), TestError> {
    // Arrange
    let path = temp_root("jsonl-read-missing").join(EVENTS_FILE);
    let store = JSONLStore::new(&path);

    // Act
    let events = store.read_all()?;

    // Assert
    assert_eq!(events, Vec::<RecordedEvent>::new());
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_truncates_partial_tail() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-partial-tail");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    let first = sample_event(20_000, "a");
    let second = sample_event(20_001, "b");
    store.append(first.clone())?;
    store.append(second.clone())?;
    let complete_len = fs::metadata(&path)?.len();
    let mut file = fs::OpenOptions::new().append(true).open(&path)?;
    file.write_all(b"{\"schemaVersion\":2,")?;
    drop(file);

    // Act
    let events = store.read_all()?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(fs::metadata(&path)?.len(), complete_len);
    assert_read_all_ids(&store, &[&first.id, &second.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_truncates_partial_only_file() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-partial-only");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    fs::write(&path, b"{\"schemaVersion\":2,")?;
    let store = JSONLStore::new(&path);

    // Act
    let events = store.read_all()?;

    // Assert
    assert_eq!(events, Vec::<RecordedEvent>::new());
    assert_eq!(fs::metadata(&path)?.len(), 0);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_skips_blank_lines() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-blank-lines");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    let first = sample_event(25_000, "a");
    let second = sample_event(25_001, "b");
    store.append(first.clone())?;
    let mut file = fs::OpenOptions::new().append(true).open(&path)?;
    file.write_all(b"\n")?;
    drop(file);
    store.append(second.clone())?;

    // Act
    let events = store.read_all()?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_read_all_ids(&store, &[&first.id, &second.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_malformed_line_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-malformed");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    fs::write(&path, b"not json\n")?;
    let store = JSONLStore::new(&path);

    // Act
    let result = store.read_all();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_unsupported_schema_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-schema");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    fs::write(
        &path,
        b"{\"schemaVersion\":1,\"id\":\"id-1\",\"timestamp\":\"1\",\"kind\":\"debug.error\"}\n",
    )?;
    let store = JSONLStore::new(&path);

    // Act
    let result = store.read_all();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_read_all_directory_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-directory");
    let path = root.join(EVENTS_FILE);
    fs::create_dir_all(&path)?;
    let store = JSONLStore::new(&path);

    // Act
    let result = store.read_all();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_truncate_keeps_prefix() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-truncate");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    let first = sample_event(30_000, "a");
    let second = sample_event(30_001, "b");
    store.append(first.clone())?;
    let second_offset = store.append(second)?;

    // Act
    store.truncate(second_offset)?;

    // Assert
    assert_read_all_ids(&store, &[&first.id])?;
    assert_eq!(fs::metadata(&path)?.len(), second_offset);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_truncate_missing_file_returns_write_failure() {
    // Arrange
    let path = temp_root("jsonl-truncate-missing").join(EVENTS_FILE);
    let store = JSONLStore::new(&path);

    // Act
    let result = store.truncate(0);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

#[test]
fn test_store_jsonl_replace_all_replaces_and_returns_offsets() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-replace");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    store.append(sample_event(35_000, "old"))?;
    let first = sample_event(35_001, "a");
    let second = sample_event(35_002, "b");
    let expected_second = serde_json::to_vec(&EventProjector::project(&first))?.len() as u64 + 1;

    // Act
    let offsets = store.replace_all(&[first.clone(), second.clone()])?;

    // Assert
    assert_eq!(offsets, vec![0, expected_second]);
    assert_eq!(file_mode(&path)?, FILE_MODE);
    assert_read_all_ids(&store, &[&first.id, &second.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_replace_all_empty_truncates_to_zero() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-replace-empty");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    store.append(sample_event(36_000, "old"))?;

    // Act
    let offsets = store.replace_all(&[])?;

    // Assert
    assert_eq!(offsets, Vec::<u64>::new());
    assert_eq!(fs::metadata(&path)?.len(), 0);
    assert_read_all_ids(&store, &[])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_replace_all_missing_parent_returns_write_failure() {
    // Arrange
    let path = temp_root("jsonl-replace-missing").join(EVENTS_FILE);
    let store = JSONLStore::new(&path);

    // Act
    let result = store.replace_all(&[sample_event(37_000, "a")]);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

#[test]
fn test_store_jsonl_truncate_to_zero_empties_file() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("jsonl-zero");
    fs::create_dir_all(&root)?;
    let path = root.join(EVENTS_FILE);
    let store = JSONLStore::new(&path);
    store.append(sample_event(40_000, "a"))?;

    // Act
    store.truncate_to_zero()?;

    // Assert
    assert_eq!(fs::metadata(&path)?.len(), 0);
    assert_eq!(file_mode(&path)?, FILE_MODE);
    assert_read_all_ids(&store, &[])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_truncate_to_zero_missing_parent_returns_write_failure() {
    // Arrange
    let path = temp_root("jsonl-zero-missing").join(EVENTS_FILE);
    let store = JSONLStore::new(&path);

    // Act
    let result = store.truncate_to_zero();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
}

#[test]
fn test_store_service_new_traversal_returns_traversal() {
    // Arrange
    let store = SessionStore::new(temp_root("service-traversal"));

    // Act
    let result = RecordingService::new(store, "../escape");

    // Assert
    assert!(matches!(result, Err(RecordingError::Traversal)));
}

#[test]
fn test_store_service_ingest_matching_session_appends() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("service-match");
    let store = SessionStore::new(&root);
    store.write_meta(&sample_meta(SESSION_ID))?;
    let events_url = store.events_url(SESSION_ID)?;
    let mut service = RecordingService::new(store, SESSION_ID)?;
    let event = sample_event(50_000, "a");

    // Act
    let offset = service.ingest(event.clone(), Some(SESSION_ID))?;

    // Assert
    assert_eq!(offset, Some(0));
    assert_eq!(service.session_id(), SESSION_ID);
    assert_eq!(service.suppressed_event_count(), 0);
    assert_read_all_ids(&JSONLStore::new(&events_url), &[&event.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_service_ingest_mismatched_session_dropped_and_counted() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("service-mismatch");
    let store = SessionStore::new(&root);
    store.write_meta(&sample_meta(SESSION_ID))?;
    let events_url = store.events_url(SESSION_ID)?;
    let mut service = RecordingService::new(store, SESSION_ID)?;
    let event = sample_event(51_000, "a");

    // Act
    let offset = service.ingest(event, Some("22222222-2222-4222-8222-222222222222"))?;

    // Assert
    assert_eq!(offset, None);
    assert_eq!(service.suppressed_event_count(), 1);
    assert_read_all_ids(&JSONLStore::new(&events_url), &[])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_service_ingest_none_expected_session_appends() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("service-none");
    let store = SessionStore::new(&root);
    store.write_meta(&sample_meta(SESSION_ID))?;
    let events_url = store.events_url(SESSION_ID)?;
    let mut service = RecordingService::new(store, SESSION_ID)?;
    let event = sample_event(52_000, "a");

    // Act
    let offset = service.ingest(event.clone(), None)?;

    // Assert
    assert_eq!(offset, Some(0));
    assert_eq!(service.suppressed_event_count(), 0);
    assert_read_all_ids(&JSONLStore::new(&events_url), &[&event.id])?;
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_service_ingest_missing_directory_returns_write_failure() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("service-missing-dir");
    let store = SessionStore::new(&root);
    let mut service = RecordingService::new(store, "s1")?;

    // Act
    let result = service.ingest(sample_event(53_000, "a"), Some("s1"));

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    Ok(())
}

#[test]
fn test_store_jsonl_append_with_redactor_redacts_keyboard_text() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("append-redactor");
    fs::create_dir_all(&root)?;
    let store = JSONLStore::new(root.join(EVENTS_FILE));
    let mut event = RecordedEvent::new(EventKind::KeyboardTextInput, EventSource::EventTap, 7);
    event.value = Some("password=hunter2".to_owned());
    event.secure_input = Some(false);

    // Act
    let offset = store.append_with_redactor(event, &Redactor::new())?;
    let restored = store.read_all()?;

    // Assert
    assert_eq!(offset, 0);
    assert_eq!(
        restored.first().and_then(|event| event.value.as_deref()),
        Some("password=[REDACTED_SECRET]")
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_store_jsonl_append_row_writes_projected_row() -> Result<(), TestError> {
    // Arrange
    let root = temp_root("append-row");
    fs::create_dir_all(&root)?;
    let store = JSONLStore::new(root.join(EVENTS_FILE));
    let event = sample_event(12, "b");
    let row = EventProjector::project(&event);

    // Act
    let offset = store.append_row(&row)?;
    let restored = store.read_all()?;

    // Assert
    assert_eq!(offset, 0);
    assert_eq!(restored, vec![event]);
    fs::remove_dir_all(&root)?;
    Ok(())
}
