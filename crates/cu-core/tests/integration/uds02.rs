// SPDX-License-Identifier: LicenseRef-Proprietary

//! `uds02`: one frame arrives in many readiness events on a real socket.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::thread;

use cu_core::uds::conn::Connection;
use cu_core::uds::frame::FrameCodec;

const FRAME_BODY_BYTES: usize = 70 * 1024;

/// Write `bytes` to `client` one byte at a time.
fn dribble(mut client: UnixStream, bytes: Vec<u8>) -> io::Result<()> {
    for byte in bytes {
        client.write_all(std::slice::from_ref(&byte))?;
        client.flush()?;
    }
    Ok(())
}

#[test]
fn uds02_chunked_partial_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let large_body = vec![b'x'; FRAME_BODY_BYTES];
    let small_body = br#"{"type":"hello"}"#.to_vec();
    let mut bytes = FrameCodec::encode(&large_body)?;
    bytes.extend_from_slice(&FrameCodec::encode(&small_body)?);
    let (server, client) = UnixStream::pair()?;
    let writer = thread::spawn(move || dribble(client, bytes));

    // Act
    let mut connection = Connection::new(server);
    let received_large = connection.read_frame()?;
    let received_small = connection.read_frame()?;

    // Assert
    assert_eq!(received_large.len(), FRAME_BODY_BYTES);
    assert_eq!(received_large, large_body);
    assert_eq!(received_small, small_body);
    writer
        .join()
        .map_err(|_| io::Error::other("writer thread panicked"))??;
    Ok(())
}
