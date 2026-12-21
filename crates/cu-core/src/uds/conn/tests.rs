// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the connection read accumulator and the send budget.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::{self, Cursor, Write};
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    ConnError, Connection, EAGAIN_RETRIES, ReadEvent, SEND_RETRY_DELAY, STALL_LINE, SendError,
    write_frame_with,
};
use crate::clock::MockClock;
use crate::uds::frame::{FrameCodec, FrameError, HEADER_LEN, MAX_BODY};
use crate::uds::pending::Pending;

fn body() -> Vec<u8> {
    br#"{"type":"hello"}"#.to_vec()
}

fn frame() -> Result<Vec<u8>, FrameError> {
    FrameCodec::encode(&body())
}

#[test]
fn test_conn_read_partial_header_returns_pending() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(vec![1_u8, 0_u8]));

    // Act
    let event = connection.read_available()?;

    // Assert
    assert_eq!(event, ReadEvent::Pending);
    assert_eq!(connection.accumulator().len(), 2);
    Ok(())
}

#[test]
fn test_conn_read_partial_body_returns_pending() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(vec![5_u8, 0_u8, 0_u8, 0_u8, 0xAA, 0xBB]));

    // Act
    let event = connection.read_available()?;

    // Assert
    assert_eq!(event, ReadEvent::Pending);
    assert_eq!(connection.accumulator().len(), 6);
    Ok(())
}

#[test]
fn test_conn_read_complete_frame_returns_body() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(frame()?));

    // Act
    let event = connection.read_available()?;

    // Assert
    assert_eq!(event, ReadEvent::Frame(body()));
    assert_eq!(connection.accumulator().len(), 0);
    Ok(())
}

#[test]
fn test_conn_read_complete_frame_keeps_trailing_bytes() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut bytes = frame()?;
    bytes.extend_from_slice(&[0xAA, 0xBB]);
    let mut connection = Connection::new(Cursor::new(bytes));

    // Act
    let event = connection.read_available()?;

    // Assert
    assert_eq!(event, ReadEvent::Frame(body()));
    assert_eq!(connection.accumulator(), &[0xAA, 0xBB]);
    Ok(())
}

#[test]
fn test_conn_read_eof_returns_closed() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));

    // Act
    let result = connection.read_available();

    // Assert
    assert_eq!(result, Err(ConnError::Closed));
}

#[test]
fn test_conn_read_declared_over_cap_returns_frame_error() {
    // Arrange
    let declared = u32::try_from(MAX_BODY + 1).unwrap_or(u32::MAX);
    let mut connection = Connection::new(Cursor::new(declared.to_le_bytes().to_vec()));

    // Act
    let result = connection.read_available();

    // Assert
    assert_eq!(
        result,
        Err(ConnError::Frame(FrameError::BodyTooLarge { declared }))
    );
}

#[test]
fn test_conn_read_zero_body_returns_frame_error() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(vec![0_u8; HEADER_LEN]));

    // Act
    let result = connection.read_available();

    // Assert
    assert_eq!(result, Err(ConnError::Frame(FrameError::EmptyBody)));
}

#[test]
fn test_conn_read_frame_returns_the_body() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(frame()?));

    // Act
    let received = connection.read_frame()?;

    // Assert
    assert_eq!(received, body());
    Ok(())
}

#[test]
fn test_conn_send_writes_length_prefixed_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));

    // Act
    let result = connection.send(&body());

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(connection.io_mut().get_ref(), &FrameCodec::encode(&body())?);
    Ok(())
}

#[test]
fn test_conn_send_stalled_returns_stalled_after_200_sleeps() {
    // Arrange
    let sleeps = Cell::new(0_usize);

    // Act
    let result = write_frame_with(
        |_| Err(io::Error::from(io::ErrorKind::WouldBlock)),
        || sleeps.set(sleeps.get().saturating_add(1)),
        &body(),
    );

    // Assert
    assert_eq!(result, Err(SendError::Stalled));
    assert_eq!(sleeps.get(), 200);
    assert_eq!(EAGAIN_RETRIES, 200);
}

#[test]
fn test_conn_send_recovers_after_two_eagain_sleeps() {
    // Arrange
    let attempts = Cell::new(0_usize);
    let sleeps = Cell::new(0_usize);

    // Act
    let result = write_frame_with(
        |bytes| match attempts.get() {
            0 | 1 => {
                attempts.set(attempts.get().saturating_add(1));
                Err(io::Error::from(io::ErrorKind::WouldBlock))
            }
            _ => {
                attempts.set(attempts.get().saturating_add(1));
                Ok(bytes.len())
            }
        },
        || sleeps.set(sleeps.get().saturating_add(1)),
        &body(),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(sleeps.get(), 2);
    assert_eq!(attempts.get(), 3);
}

#[test]
fn test_conn_send_zero_write_returns_closed() {
    // Arrange
    let sleeps = Cell::new(0_usize);

    // Act
    let result = write_frame_with(|_| Ok(0), || sleeps.set(1), &body());

    // Assert
    assert_eq!(result, Err(SendError::Closed));
    assert_eq!(sleeps.get(), 0);
}

#[test]
fn test_conn_send_other_error_returns_io_error() {
    // Arrange
    let expected = SendError::Io(io::ErrorKind::BrokenPipe);

    // Act
    let result = write_frame_with(
        |_| Err(io::Error::from(io::ErrorKind::BrokenPipe)),
        || {},
        &body(),
    );

    // Assert
    assert_eq!(result, Err(expected));
}

#[test]
fn test_conn_send_partial_writes_complete_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let written = RefCell::new(Vec::new());

    // Act
    let result = write_frame_with(
        |bytes| {
            let take = bytes.len().min(3);
            let chunk = bytes.get(..take).unwrap_or(&[]);
            written.borrow_mut().extend_from_slice(chunk);
            Ok(take)
        },
        || {},
        &body(),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(*written.borrow(), FrameCodec::encode(&body())?);
    Ok(())
}

#[test]
fn test_conn_send_empty_body_returns_frame_error() {
    // Act
    let result = write_frame_with(|_| Ok(0), || {}, &[]);

    // Assert
    assert_eq!(result, Err(SendError::Frame(FrameError::EmptyBody)));
}

#[test]
fn test_conn_stall_line_is_exact() {
    // Arrange
    let expected = "anton-cu runtime: dropping stalled client (send blocked >2s)\n";

    // Act
    let line = STALL_LINE;

    // Assert
    assert_eq!(line, expected);
    assert_eq!(line.len(), 61);
}

#[test]
fn test_conn_error_display_returns_each_message() {
    assert_eq!(ConnError::Closed.to_string(), "the connection closed");
    assert_eq!(
        ConnError::Io(io::ErrorKind::BrokenPipe).to_string(),
        "the connection read failed: BrokenPipe"
    );
    assert_eq!(
        ConnError::Frame(FrameError::EmptyBody).to_string(),
        "the connection frame failed: the declared body length is zero"
    );
}

#[test]
fn test_conn_send_error_display_returns_each_message() {
    assert_eq!(
        SendError::Stalled.to_string(),
        "the send blocked for more than two seconds"
    );
    assert_eq!(
        SendError::Closed.to_string(),
        "the connection closed while sending"
    );
    assert_eq!(
        SendError::Io(io::ErrorKind::BrokenPipe).to_string(),
        "the connection write failed: BrokenPipe"
    );
    assert_eq!(
        SendError::Frame(FrameError::EmptyBody).to_string(),
        "the connection could not encode the frame: the declared body length is zero"
    );
}

/// A reader that serves the queued chunks and then would block.
struct ScriptedReader {
    chunks: VecDeque<Vec<u8>>,
}

impl ScriptedReader {
    fn new(chunks: Vec<Vec<u8>>) -> Self {
        Self {
            chunks: chunks.into(),
        }
    }
}

impl io::Read for ScriptedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let Some(chunk) = self.chunks.pop_front() else {
            return Err(io::Error::from(io::ErrorKind::WouldBlock));
        };
        let count = chunk.len().min(buffer.len());
        let Some(head) = chunk.get(..count) else {
            return Ok(0);
        };
        let Some(target) = buffer.get_mut(..count) else {
            return Ok(0);
        };
        target.copy_from_slice(head);
        Ok(count)
    }
}

#[test]
fn test_conn_read_available_returns_buffered_second_frame_before_would_block()
-> Result<(), ConnError> {
    // Arrange: two coalesced frames arrive in one read; the socket then blocks.
    let first = FrameCodec::encode(b"one").map_err(ConnError::Frame)?;
    let second = FrameCodec::encode(b"two").map_err(ConnError::Frame)?;
    let mut coalesced = first;
    coalesced.extend_from_slice(&second);
    let mut connection = Connection::new(ScriptedReader::new(vec![coalesced]));

    // Act
    let body_one = connection.read_available()?;
    let body_two = connection.read_available()?;
    let after = connection.read_available()?;

    // Assert: the buffered frame leaves before the socket is polled again.
    assert_eq!(body_one, ReadEvent::Frame(b"one".to_vec()));
    assert_eq!(body_two, ReadEvent::Frame(b"two".to_vec()));
    assert_eq!(after, ReadEvent::Pending);
    Ok(())
}

#[test]
fn test_conn_read_available_reuses_scratch_across_reads() -> Result<(), ConnError> {
    // Arrange: two separate reads on one connection.
    let first = FrameCodec::encode(b"one").map_err(ConnError::Frame)?;
    let second = FrameCodec::encode(b"two").map_err(ConnError::Frame)?;
    let mut connection = Connection::new(ScriptedReader::new(vec![first, second]));

    // Act
    let body_one = connection.read_available()?;
    let body_two = connection.read_available()?;

    // Assert
    assert_eq!(body_one, ReadEvent::Frame(b"one".to_vec()));
    assert_eq!(body_two, ReadEvent::Frame(b"two".to_vec()));
    Ok(())
}

/// A reader that fails every read with one error kind.
struct FailingReader {
    kind: io::ErrorKind,
}

impl io::Read for FailingReader {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from(self.kind))
    }
}

#[test]
fn test_conn_read_would_block_returns_pending() {
    // Arrange
    let mut connection = Connection::new(FailingReader {
        kind: io::ErrorKind::WouldBlock,
    });

    // Act
    let result = connection.read_available();

    // Assert
    assert_eq!(result, Ok(ReadEvent::Pending));
    assert_eq!(connection.accumulator().len(), 0);
}

#[test]
fn test_conn_read_error_returns_its_io_kind() {
    // Arrange
    let mut connection = Connection::new(FailingReader {
        kind: io::ErrorKind::BrokenPipe,
    });

    // Act
    let result = connection.read_available();

    // Assert
    assert_eq!(result, Err(ConnError::Io(io::ErrorKind::BrokenPipe)));
}

#[test]
fn test_conn_read_frame_partial_then_eof_returns_closed() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(vec![1_u8, 0_u8]));

    // Act
    let result = connection.read_frame();

    // Assert
    assert_eq!(result, Err(ConnError::Closed));
}

#[test]
fn test_conn_read_frame_returns_a_buffered_second_frame_before_eof() -> Result<(), ConnError> {
    // Arrange: two frames in one stream, then EOF.
    let first = FrameCodec::encode(b"one").map_err(ConnError::Frame)?;
    let second = FrameCodec::encode(b"two").map_err(ConnError::Frame)?;
    let mut bytes = first;
    bytes.extend_from_slice(&second);
    let mut connection = Connection::new(std::io::Cursor::new(bytes));

    // Act
    let body_one = connection.read_frame()?;
    let body_two = connection.read_frame()?;

    // Assert: the buffered second frame survives the peer's close.
    assert_eq!(body_one, b"one");
    assert_eq!(body_two, b"two");
    Ok(())
}

#[test]
fn test_uds05_capture_matches_the_eagain_budget() -> Result<(), Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/send-eagain-budget.json"
    );
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let observed = &doc["observed"];
    assert_eq!(observed["sleeps"].as_u64(), Some(EAGAIN_RETRIES as u64));
    assert_eq!(
        observed["sleep_ms"].as_u64(),
        Some(SEND_RETRY_DELAY.as_millis() as u64)
    );
    assert_eq!(observed["retry_cap"].as_u64(), Some(1999));
    assert_eq!(observed["budget_seconds"].as_f64(), Some(2.0));
    Ok(())
}

#[test]
fn test_conn_close_marks_only_in_flight_pending_disconnected() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register("req-live");
    pending.register("req-done");
    pending.complete("req-done");

    // Act
    connection.close(&mut pending);

    // Assert
    assert!(connection.is_closed());
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.cancelled_reason("req-live"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-done"), None);
    assert_eq!(
        pending.entry("req-done").map(|entry| entry.completed()),
        Some(true)
    );
}

#[test]
fn test_conn_close_is_idempotent() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register("req-a");
    connection.close(&mut pending);
    pending.register("req-b");

    // Act
    connection.close(&mut pending);

    // Assert
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-b"), None);
    assert_eq!(pending.len(), 2);
}

#[test]
fn test_conn_close_with_empty_pending_leaves_the_registry_empty() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();

    // Act
    connection.close(&mut pending);

    // Assert
    assert!(connection.is_closed());
    assert_eq!(pending.len(), 0);
}

#[test]
fn test_conn_close_never_closes_the_underlying_stream() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();

    // Act
    connection.close(&mut pending);
    connection.io_mut().write_all(b"still-open")?;

    // Assert
    assert_eq!(connection.io_mut().get_ref().as_slice(), b"still-open");
    Ok(())
}

#[test]
fn test_conn_logical_close_delegates_to_close() {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register("req-a");

    // Act
    connection.logical_close(&mut pending);

    // Assert
    assert!(connection.is_closed());
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
}

fn clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn clock_unused() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn test_conn_close_returns_one_disconnected_line_per_live_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register_request("req-live", "list_apps");
    pending.register_request("req-done", "get_app_state");
    pending.complete("req-done");

    // Act
    let lines = connection.close(&mut pending);

    // Assert
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].matches('\n').count(), 1);
    let parsed: Value = serde_json::from_str(&lines[0])?;
    assert_eq!(keys_of(&parsed).len(), 8);
    assert_eq!(parsed["request_id"], json!("req-live"));
    assert_eq!(parsed["method"], json!("list_apps"));
    assert_eq!(parsed["error_code"], json!("disconnected"));
    assert_eq!(parsed["stage"], json!("queue"));
    assert_eq!(parsed["queue_ms"], json!(0));
    assert_eq!(parsed["permission_ms"], json!(0));
    assert_eq!(parsed["ax_ms"], json!(0));
    assert_eq!(parsed["capture_ms"], json!(0));
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.cancelled_reason("req-live"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-done"), None);
    assert_eq!(
        pending
            .entry("req-live")
            .and_then(|entry| entry.stopped_ns()),
        None
    );
    assert!(pending.input_session().is_closed());
    Ok(())
}

#[test]
fn test_conn_close_with_clock_stamps_stop_and_closes_the_input_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register_request("req-live", "list_apps");
    let clock = clock_at(250);

    // Act
    let lines = connection.close_with_clock(&mut pending, &clock);

    // Assert
    assert_eq!(lines.len(), 1);
    let parsed: Value = serde_json::from_str(&lines[0])?;
    assert_eq!(parsed["request_id"], json!("req-live"));
    assert_eq!(parsed["error_code"], json!("disconnected"));
    assert_eq!(
        pending
            .entry("req-live")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(250).as_nanos())
    );
    assert_eq!(pending.len(), 1);
    assert!(pending.input_session().is_closed());
    Ok(())
}

#[test]
fn test_conn_close_with_clock_is_idempotent_and_returns_no_second_line()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    pending.register_request("req-live", "list_apps");
    let first_clock = clock_at(250);
    let second_clock = clock_unused();
    let _first = connection.close_with_clock(&mut pending, &first_clock);

    // Act
    let second = connection.close_with_clock(&mut pending, &second_clock);

    // Assert
    assert_eq!(second, Vec::<String>::new());
    assert_eq!(
        pending
            .entry("req-live")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(250).as_nanos())
    );
    Ok(())
}

#[test]
fn test_conn_close_with_empty_pending_closes_the_input_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();

    // Act
    let lines = connection.close(&mut pending);

    // Assert
    assert_eq!(lines, Vec::<String>::new());
    assert!(pending.input_session().is_closed());
    assert_eq!(pending.len(), 0);
    Ok(())
}

#[test]
fn test_conn_close_with_clock_never_closes_the_underlying_stream()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut connection = Connection::new(Cursor::new(Vec::<u8>::new()));
    let mut pending = Pending::new();
    let clock = clock_at(10);

    // Act
    let _lines = connection.close_with_clock(&mut pending, &clock);
    connection.io_mut().write_all(b"still-open")?;

    // Assert
    assert_eq!(connection.io_mut().get_ref().as_slice(), b"still-open");
    Ok(())
}
