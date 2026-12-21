// SPDX-License-Identifier: LicenseRef-Proprietary

//! The streaming connection state machine.
//!
//! One receive reads at most 64 KiB and appends it to a persistent
//! accumulator. A complete frame leaves the accumulator before the dispatcher
//! sees it. A send is non-blocking and retries `EAGAIN` at 10 ms for 200
//! sleeps before the connection drops the client (`DESIGN.md` §6.1).

use std::fmt;
use std::io::{self, Read, Write};
use std::time::Duration;

use super::frame::{FrameCodec, FrameError, HEADER_LEN};
use super::pending::Pending;
use crate::clock::Clock;

/// The receive size of one readiness event: 64 KiB.
pub const RECV_CHUNK: usize = 65_536;

/// The number of 10 ms sleeps before a blocked send drops the client.
pub const EAGAIN_RETRIES: usize = 200;

/// The delay between two `EAGAIN` send attempts.
pub const SEND_RETRY_DELAY: Duration = Duration::from_millis(10);

/// The stderr line that the server writes when it drops a stalled client.
pub const STALL_LINE: &str = "anton-cu runtime: dropping stalled client (send blocked >2s)\n";

/// One read event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadEvent {
    /// A complete frame left the accumulator.
    Frame(Vec<u8>),
    /// The accumulator holds a partial frame; wait for the next event.
    Pending,
}

/// A stream connection over any `Read + Write` value.
#[derive(Debug)]
pub struct Connection<IO> {
    io: IO,
    accumulator: Vec<u8>,
    scratch: Vec<u8>,
    closed: bool,
}

impl<IO> Connection<IO> {
    /// Wrap `io` in a connection with an empty accumulator.
    #[must_use]
    pub fn new(io: IO) -> Self {
        Self {
            io,
            accumulator: Vec::new(),
            scratch: vec![0_u8; RECV_CHUNK],
            closed: false,
        }
    }

    /// Return the bytes of a partial frame that the next read must extend.
    #[must_use]
    pub fn accumulator(&self) -> &[u8] {
        &self.accumulator
    }

    /// Return the wrapped stream.
    pub fn io_mut(&mut self) -> &mut IO {
        &mut self.io
    }

    /// Return whether the logical close already ran.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Logically close the connection without closing the wrapped stream.
    ///
    /// The call is idempotent. It marks every non-completed pending request
    /// cancelled `"disconnected"`, closes the input session and leaves every
    /// entry in place. It returns one compact diagnostics line per newly
    /// interrupted request. It never calls `close(2)` on the wrapped stream.
    pub fn close(&mut self, pending: &mut Pending) -> Vec<String> {
        self.close_with(pending, None)
    }

    /// Logically close the connection; the alias of [`Connection::close`].
    pub fn logical_close(&mut self, pending: &mut Pending) -> Vec<String> {
        self.close(pending)
    }

    /// Logically close the connection, stamping stop times from `clock`.
    ///
    /// The call is idempotent and returns one compact diagnostics line per
    /// newly interrupted request. It never calls `close(2)` on the wrapped
    /// stream.
    pub fn close_with_clock(&mut self, pending: &mut Pending, clock: &dyn Clock) -> Vec<String> {
        self.close_with(pending, Some(clock))
    }

    /// Shared logical close with an optional stop-stamp clock.
    fn close_with(&mut self, pending: &mut Pending, clock: Option<&dyn Clock>) -> Vec<String> {
        if self.closed {
            return Vec::new();
        }
        self.closed = true;
        let interruptions = match clock {
            Some(clock) => pending.disconnect_with_clock(clock),
            None => pending.cancel_all_entries(),
        };
        let _ = pending.close_input_session();
        interruptions
            .iter()
            .map(super::pending::Interruption::line)
            .collect()
    }
}

impl<IO: Read> Connection<IO> {
    /// Return a buffered frame, or read one 64 KiB chunk into the reusable
    /// scratch buffer and return a frame when the accumulator holds one.
    ///
    /// A complete frame leaves the accumulator before the caller dispatches it.
    /// A frame that is already complete in the accumulator is returned before
    /// the socket is polled, so a pipelined frame is never stranded behind a
    /// would-block read.
    ///
    /// # Errors
    ///
    /// Return `ConnError::Closed` at end of stream, `ConnError::Io` when the
    /// read fails, and `ConnError::Frame` for a malformed length prefix.
    pub fn read_available(&mut self) -> Result<ReadEvent, ConnError> {
        if let ReadEvent::Frame(body) = self.take_frame()? {
            return Ok(ReadEvent::Frame(body));
        }
        match self.io.read(&mut self.scratch) {
            Ok(0) => Err(ConnError::Closed),
            Ok(count) => {
                let chunk = self.scratch.get(..count).unwrap_or_default();
                self.accumulator.extend_from_slice(chunk);
                self.take_frame()
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(ReadEvent::Pending),
            Err(error) => Err(ConnError::Io(error.kind())),
        }
    }

    /// Read events until the accumulator holds one complete frame.
    ///
    /// # Errors
    ///
    /// Return the typed errors of [`Connection::read_available`].
    pub fn read_frame(&mut self) -> Result<Vec<u8>, ConnError> {
        loop {
            // A frame may already be buffered: return it before touching the
            // stream, because a peer close must not discard a complete frame.
            if let ReadEvent::Frame(body) = self.take_frame()? {
                return Ok(body);
            }
            match self.read_available()? {
                ReadEvent::Frame(body) => return Ok(body),
                ReadEvent::Pending => {}
            }
        }
    }

    /// Return a complete frame from the accumulator and remove its bytes.
    fn take_frame(&mut self) -> Result<ReadEvent, ConnError> {
        if self.accumulator.len() < HEADER_LEN {
            return Ok(ReadEvent::Pending);
        }
        match FrameCodec::decode(&self.accumulator) {
            Ok(decoded) => {
                let consumed = self.accumulator.len().saturating_sub(decoded.rest.len());
                let body = decoded.body.to_vec();
                self.accumulator.drain(..consumed);
                Ok(ReadEvent::Frame(body))
            }
            Err(FrameError::IncompleteBody { .. }) => Ok(ReadEvent::Pending),
            Err(error) => Err(ConnError::Frame(error)),
        }
    }
}

impl<IO: Write> Connection<IO> {
    /// Send one length-prefixed frame, retrying `EAGAIN` in real time.
    ///
    /// # Errors
    ///
    /// Return the typed errors of [`write_frame_with`].
    pub fn send(&mut self, body: &[u8]) -> Result<(), SendError> {
        self.send_with(body, || std::thread::sleep(SEND_RETRY_DELAY))
    }

    /// Send one frame, taking each `EAGAIN` pause from `sleep`.
    ///
    /// A test passes a counting closure, so the budget runs without waiting.
    ///
    /// # Errors
    ///
    /// Return the typed errors of [`write_frame_with`].
    pub fn send_with(&mut self, body: &[u8], sleep: impl FnMut()) -> Result<(), SendError> {
        write_frame_with(|bytes| self.io.write(bytes), sleep, body)
    }
}

/// Write one length-prefixed frame through `write`.
///
/// The function accepts partial writes. It pauses through `sleep` on
/// `EAGAIN`, up to [`EAGAIN_RETRIES`] times, and then reports a stall.
///
/// # Errors
///
/// Return `SendError::Frame` when the body cannot be encoded,
/// `SendError::Closed` when the peer closes, `SendError::Io` for another
/// write failure, and `SendError::Stalled` when the budget runs out.
pub fn write_frame_with(
    mut write: impl FnMut(&[u8]) -> io::Result<usize>,
    mut sleep: impl FnMut(),
    body: &[u8],
) -> Result<(), SendError> {
    let frame = FrameCodec::encode(body).map_err(SendError::Frame)?;
    let mut offset = 0_usize;
    let mut retries = 0_usize;
    while offset < frame.len() {
        let remaining = frame.get(offset..).unwrap_or_default();
        match write(remaining) {
            Ok(0) => return Err(SendError::Closed),
            Ok(written) => {
                offset = offset.saturating_add(written.min(remaining.len()));
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if retries >= EAGAIN_RETRIES {
                    return Err(SendError::Stalled);
                }
                sleep();
                retries = retries.saturating_add(1);
            }
            Err(error) => return Err(SendError::Io(error.kind())),
        }
    }
    Ok(())
}

/// A typed connection read failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnError {
    /// The peer closed the stream.
    Closed,
    /// The stream read failed.
    Io(io::ErrorKind),
    /// The length prefix or body was malformed.
    Frame(FrameError),
}

impl fmt::Display for ConnError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => formatter.write_str("the connection closed"),
            Self::Io(kind) => write!(formatter, "the connection read failed: {kind:?}"),
            Self::Frame(error) => write!(formatter, "the connection frame failed: {error}"),
        }
    }
}

impl std::error::Error for ConnError {}

/// A typed connection send failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendError {
    /// The send paused through every retry and the client is dropped.
    Stalled,
    /// The peer closed the stream.
    Closed,
    /// The stream write failed.
    Io(io::ErrorKind),
    /// The body could not be encoded as a frame.
    Frame(FrameError),
}

impl fmt::Display for SendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stalled => formatter.write_str("the send blocked for more than two seconds"),
            Self::Closed => formatter.write_str("the connection closed while sending"),
            Self::Io(kind) => write!(formatter, "the connection write failed: {kind:?}"),
            Self::Frame(error) => {
                write!(
                    formatter,
                    "the connection could not encode the frame: {error}"
                )
            }
        }
    }
}

impl std::error::Error for SendError {}

#[cfg(test)]
mod tests;
