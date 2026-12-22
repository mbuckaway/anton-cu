// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shared capture-source channel and lifecycle contract.
//!
//! Platform callbacks push one [`RecordedEvent`] into the single
//! [`EventSink`] channel and return. The pipeline thread owns normalisation,
//! filtering, redaction and storage.

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use super::event::RecordedEvent;

/// Report that the recording pipeline receiver is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SinkClosed;

/// Hold the channel sender that carries recorded events to the pipeline thread.
#[derive(Debug, Clone)]
pub struct EventSink(Sender<RecordedEvent>);

impl EventSink {
    /// Wrap one channel sender.
    #[must_use]
    pub const fn new(sender: Sender<RecordedEvent>) -> Self {
        Self(sender)
    }

    /// Create a connected sink and receiver pair.
    #[must_use]
    pub fn channel() -> (Self, Receiver<RecordedEvent>) {
        let (sender, receiver) = mpsc::channel();
        (Self(sender), receiver)
    }

    /// Push one event to the pipeline thread.
    ///
    /// # Errors
    ///
    /// Return [`SinkClosed`] when the pipeline receiver is gone.
    pub fn send(&self, event: RecordedEvent) -> Result<(), SinkClosed> {
        self.0.send(event).map_err(|_| SinkClosed)
    }
}

/// Report why a capture source cannot start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    /// The platform refused to create the capture source.
    Unavailable,
}

impl fmt::Display for SourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("capture source unavailable"),
        }
    }
}

impl std::error::Error for SourceError {}

/// A capture source that the recording coordinator starts and stops.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait RecordingSource: Send {
    /// Start capturing events.
    ///
    /// # Errors
    ///
    /// Return [`SourceError::Unavailable`] when the platform cannot create the
    /// source.
    fn start(&mut self) -> Result<(), SourceError>;

    /// Stop capturing events and release the platform resources and the sink.
    fn stop(&mut self);

    /// Attach the pipeline sink before the source starts.
    fn arm(&mut self, sink: EventSink);
}

#[cfg(test)]
mod tests;
