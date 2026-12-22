// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the wire codec and the tool catalog contracts.

mod ax;
mod r#in;
mod rec;
mod res;
mod schema;
mod uds;

use std::cell::Cell;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use cu_core::uds::conn::{
    ConnError, Connection, EAGAIN_RETRIES, SEND_RETRY_DELAY, STALL_LINE, SendError,
    write_frame_with,
};
use cu_core::uds::frame::{FrameCodec, FrameError, MAX_BODY};

fn artifact() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn uds03_body_cap_close_no_reply() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let cap = artifact["framing"]["maxBodyBytes"]
        .as_u64()
        .ok_or_else(|| std::io::Error::other("maxBodyBytes"))?;
    let cap = usize::try_from(cap)?;
    let declared = u32::try_from(cap + 1)?;
    let (mut client, server) = UnixStream::pair()?;
    client.write_all(&declared.to_le_bytes())?;
    client.flush()?;

    // Act
    let server_thread = thread::spawn(move || {
        let mut connection = Connection::new(server);
        connection.read_frame()
    });
    let mut reply = [0_u8; 1];
    let received = client.read(&mut reply)?;
    let result = server_thread
        .join()
        .map_err(|_| std::io::Error::other("the server thread panicked"))?;

    // Assert
    assert_eq!(cap, MAX_BODY);
    assert_eq!(
        result,
        Err(ConnError::Frame(FrameError::BodyTooLarge { declared }))
    );
    assert!(FrameError::BodyTooLarge { declared }.closes_without_reply());
    assert_eq!(received, 0);
    Ok(())
}

#[test]
fn uds04_send_stall_drop() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut writer, reader) = UnixStream::pair()?;
    writer.set_nonblocking(true)?;
    reader.set_nonblocking(true)?;
    let body = vec![0_u8; MAX_BODY];
    let sleeps = Cell::new(0_usize);

    // Act
    let result = write_frame_with(
        |bytes| writer.write(bytes),
        || sleeps.set(sleeps.get().saturating_add(1)),
        &body,
    );
    drop(reader);
    let mut line = Vec::new();
    line.write_all(STALL_LINE.as_bytes())?;

    // Assert
    assert_eq!(result, Err(SendError::Stalled));
    assert_eq!(sleeps.get(), EAGAIN_RETRIES);
    assert_eq!(
        line,
        b"anton-cu runtime: dropping stalled client (send blocked >2s)\n".to_vec()
    );
    Ok(())
}

#[test]
fn uds05_send_eagain_budget() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/send-eagain-budget.json"
    ))?;
    let observation: serde_json::Value = serde_json::from_str(&fixture)?;
    let observed_sleeps = observation["observed"]["sleeps"]
        .as_u64()
        .ok_or_else(|| std::io::Error::other("observed.sleeps"))?;
    let body = vec![b'e'; 2 * 1024 * 1024];
    let expected = body.clone();
    let (mut writer, reader) = UnixStream::pair()?;
    let reader_thread = thread::spawn(move || {
        let mut reader = reader;
        FrameCodec::read_frame(&mut reader)
    });
    let sleeps = Cell::new(0_usize);

    // Act
    let result = write_frame_with(
        |bytes| writer.write(bytes),
        || sleeps.set(sleeps.get().saturating_add(1)),
        &body,
    );
    let received = reader_thread
        .join()
        .map_err(|_| std::io::Error::other("reader thread panicked"))?;

    // Assert
    assert_eq!(observed_sleeps, 200);
    assert_eq!(usize::try_from(observed_sleeps)?, EAGAIN_RETRIES);
    assert_eq!(SEND_RETRY_DELAY, Duration::from_millis(10));
    assert_eq!(result, Ok(()));
    assert_eq!(received, Ok(expected));
    assert!(
        sleeps.get() < EAGAIN_RETRIES,
        "the reader drained the socket within the retry budget"
    );
    Ok(())
}
