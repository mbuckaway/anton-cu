// SPDX-License-Identifier: LicenseRef-Proprietary

//! The seven platform traits and the core types that cross the seam.
//!
//! The signatures name only core types, so the same traits compile on every
//! target. [`crate::clock`] and [`crate::paths`] hold the two utility traits.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Identify an application by bundle identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppId(String);

impl AppId {
    /// Create an application id from a bundle identifier.
    pub fn new(bundle_id: impl Into<String>) -> Self {
        Self(bundle_id.into())
    }

    /// Return the bundle identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Hold one accessibility snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The number of nodes that the snapshot holds.
    pub node_count: usize,
}

/// Hold one captured frame as encoded image bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The encoded image bytes.
    pub bytes: Vec<u8>,
}

/// Describe one input event for an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// A key press identified by a virtual key code.
    Key {
        /// The virtual key code.
        code: u16,
    },
    /// A pointer click at a screen coordinate.
    Click {
        /// The horizontal screen coordinate.
        x: i32,
        /// The vertical screen coordinate.
        y: i32,
    },
}

/// Report the permission state without prompting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionStatus {
    /// Whether accessibility is granted.
    pub accessibility: bool,
    /// Whether screen recording is granted.
    pub screen_recording: bool,
}

/// Identify a verified local peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerIdentity {
    /// The process id that owns the peer socket.
    pub pid: u32,
}

/// Report a platform failure at the seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformError {
    /// The platform service is unavailable.
    Unavailable,
    /// The caller may not use the platform service.
    Denied,
    /// The platform call exceeded its deadline.
    TimedOut,
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("platform service unavailable"),
            Self::Denied => f.write_str("permission denied"),
            Self::TimedOut => f.write_str("platform call timed out"),
        }
    }
}

impl std::error::Error for PlatformError {}

/// Read accessibility state from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Observation {
    /// Return the accessibility snapshot for one application.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot read the snapshot.
    fn snapshot(&self, app: &AppId) -> Result<Snapshot, PlatformError>;
}

/// Capture screen content from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Capture {
    /// Capture one frame for one application.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot capture the frame.
    fn capture(&self, app: &AppId) -> Result<Frame, PlatformError>;
}

/// Deliver input events to the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Input {
    /// Deliver one event to one application without activating it.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot deliver the event.
    fn post_event(&self, app: &AppId, event: &InputEvent) -> Result<(), PlatformError>;
}

/// Read permission state from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Permissions {
    /// Return the current permission state without prompting.
    fn status(&self) -> PermissionStatus;
}

/// List processes and windows from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ProcessAndWindows {
    /// Return the running applications.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot list applications.
    fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
}

/// Verify peer identity and installation state from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait SecurityAndInstallation {
    /// Verify a peer audit token and return its identity.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the peer is not verified.
    fn verify_peer(&self, token: &[u8; 32]) -> Result<PeerIdentity, PlatformError>;
}

/// Describe one application in the `list_apps` result.
///
/// `pid` 0 marks an installed app that is not running. The wire keys are
/// snake_case and explicit, because the result crosses the socket (RD-5A).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    /// The localized application name.
    pub name: String,
    /// The bundle identifier.
    #[serde(rename = "bundle_id")]
    pub bundle_id: String,
    /// The process id, or 0 when the app is not running.
    pub pid: i32,
    /// Whether the app is running.
    pub is_running: bool,
}

impl AppEntry {
    /// Build an entry from a name, a bundle id and a process id.
    ///
    /// A non-zero pid sets `is_running`.
    #[must_use]
    pub fn new(name: impl Into<String>, bundle_id: impl Into<String>, pid: i32) -> Self {
        Self {
            name: name.into(),
            bundle_id: bundle_id.into(),
            pid,
            is_running: pid > 0,
        }
    }
}

/// List the applications that a tool can target.
///
/// The trait is the platform seam for `list_apps`: `cu-macos` implements it
/// with AppKit, and a unit test replaces it with a `mockall` mock.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait AppLister {
    /// Return the applications, filtered to running ones when `running_only`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot list applications.
    fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
}

#[cfg(test)]
mod tests;
