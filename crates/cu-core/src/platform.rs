// SPDX-License-Identifier: LicenseRef-Proprietary

//! The six core platform traits and the AX observation-provider seam.
//!
//! The signatures name only core types, so the same traits compile on every
//! target. [`ObservationProvider`] extends the observation seam for per-node
//! accessibility reads. [`crate::clock`] and [`crate::paths`] hold the two
//! utility traits.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::observation::snapshot::AxSnapshot;
use crate::screenshot::{CaptureError, CaptureResult, ScreenshotRequest};
use crate::tools::click::{Button, COUNT_MIN, HOLD_MS_DEFAULT};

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
        /// The requested click count.
        count: u32,
        /// The requested mouse button.
        button: Button,
        /// The requested press duration in milliseconds.
        hold_ms: i64,
        /// The requested pre-down hover dwell in milliseconds.
        hover_ms: Option<i64>,
    },
}

impl InputEvent {
    /// Build a default left click at `(x, y)`.
    #[must_use]
    pub const fn click(x: i32, y: i32) -> Self {
        Self::Click {
            x,
            y,
            count: COUNT_MIN,
            button: Button::Left,
            hold_ms: HOLD_MS_DEFAULT,
            hover_ms: None,
        }
    }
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
    /// Capture one bounded screenshot for `request`.
    ///
    /// # Errors
    ///
    /// Return [`CaptureError`] with the source taxonomy: case 0 message,
    /// case 1 crop miss, or case 2 permission denied.
    fn capture(&self, request: &ScreenshotRequest) -> Result<CaptureResult, CaptureError>;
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

/// The FFI boundary for one input event post.
///
/// The boundary exposes both the pid-scoped delivery call and the prohibited
/// global post so a spy can prove that the delivery path calls only the
/// pid-scoped operation (RD-6). Implementations refuse a global post with
/// [`PlatformError::Denied`] and call no global platform symbol.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait EventBoundary {
    /// Deliver one event to one process id.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot deliver the event.
    fn post_to_pid(&self, pid: i32, event: &InputEvent) -> Result<(), PlatformError>;

    /// Deliver one event through the SkyLight channel.
    ///
    /// A boundary without a SkyLight path refuses with
    /// [`PlatformError::Unavailable`]; it never falls back to the public path.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the SkyLight channel cannot deliver.
    fn post_to_pid_skylight(&self, _pid: i32, _event: &InputEvent) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable)
    }

    /// Refuse a global event post.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError::Denied`]; implementations never call a global
    /// post symbol.
    fn post_global(&self, event: &InputEvent) -> Result<(), PlatformError>;
}

/// Deliver one input event to a single process id and never globally.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] when `pid` is not positive; otherwise
/// propagate the boundary error.
pub fn post_event_to_pid(
    boundary: &(impl EventBoundary + ?Sized),
    pid: i32,
    event: &InputEvent,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    boundary.post_to_pid(pid, event)
}

/// Read permission state from the platform.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Permissions {
    /// Return the current permission state without prompting.
    fn status(&self) -> PermissionStatus;
}

/// A window frame in screen points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBounds {
    /// Horizontal origin.
    pub x: f64,
    /// Vertical origin.
    pub y: f64,
    /// Window width.
    pub width: f64,
    /// Window height.
    pub height: f64,
}

/// One on-screen window reported by the platform.
#[derive(Debug, Clone, PartialEq)]
pub struct PlatformWindow {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id.
    pub pid: i32,
    /// The window layer.
    pub layer: i32,
    /// The window frame.
    pub bounds: WindowBounds,
    /// The window title; empty when untitled.
    pub title: String,
}

/// One accessibility-only standard-window supplement.
#[derive(Debug, Clone, PartialEq)]
pub struct SupplementalWindow {
    /// The window-server id.
    pub window_id: u32,
    /// The accessibility subrole.
    pub subrole: String,
    /// The window title.
    pub title: String,
    /// The window frame.
    pub bounds: WindowBounds,
}

/// Names one running application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLabel {
    /// The bundle identifier, when present.
    pub bundle_id: Option<String>,
    /// The localized name, when present.
    pub name: Option<String>,
}

impl AppLabel {
    /// Return the bundle identifier, else the localized name, skipping empties.
    #[must_use]
    pub fn preferred_name(&self) -> Option<&str> {
        self.bundle_id
            .as_deref()
            .filter(|value| !value.is_empty())
            .or_else(|| self.name.as_deref().filter(|value| !value.is_empty()))
    }
}

/// Classify an application for Chromium-family observation and input routing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AppClassification {
    /// Whether the app is Electron-like.
    pub is_electron: bool,
    /// Whether the app is CEF-like.
    pub has_cef: bool,
    /// Whether the app exposes a Chromium input surface.
    pub has_chromium_input_surface: bool,
}

impl AppClassification {
    /// Return true when the app needs Chromium accessibility priming.
    #[must_use]
    pub const fn needs_chromium_prime(self) -> bool {
        self.is_electron || self.has_cef || self.has_chromium_input_surface
    }
}

/// The AX messaging timeout used by the supplemental window query.
pub const AX_MESSAGING_TIMEOUT_SECONDS: f32 = 0.2;

/// Name the target of one observation snapshot capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// The target process id.
    pub pid: i32,
    /// The explicit window id, when scoped.
    pub window_id: Option<u32>,
}

/// Read-only usage metadata for one application bundle.
///
/// The macOS implementation reads this from Spotlight. A platform without
/// usage metadata returns `None` from [`ProcessAndWindows::app_usage`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppUsage {
    /// The ISO 8601 UTC last-used timestamp, when known.
    pub last_used_date: Option<String>,
    /// The Spotlight use count, when known.
    pub use_count: Option<i64>,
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

    /// Return the applications, filtered to running ones when `running_only`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot list applications.
    fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;

    /// Return read-only usage metadata for `bundle_id`, when available.
    ///
    /// The default returns `None`, so platforms without usage metadata need no
    /// override.
    fn app_usage(&self, _bundle_id: &str) -> Option<AppUsage> {
        None
    }

    /// Return every on-screen window reported by the window server.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot list windows.
    fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;

    /// Return accessibility-only standard-window supplements for `pid`.
    ///
    /// The implementation sets the AX messaging timeout to `timeout_seconds`
    /// before reading the application element.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the accessibility query fails.
    fn supplemental_windows(
        &self,
        pid: i32,
        timeout_seconds: f32,
    ) -> Result<Vec<SupplementalWindow>, PlatformError>;

    /// Return the bundle id or localized name for one running pid.
    fn app_label(&self, pid: i32) -> Option<AppLabel>;

    /// Open `app` without activating it and wait up to `timeout` for its pid.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the launch request fails.
    fn launch_app(&self, app: &str, timeout: Duration) -> Result<Option<i32>, PlatformError>;

    /// Return the frontmost application pid, when known.
    fn frontmost_pid(&self) -> Option<i32>;

    /// Activate `pid` without raising a window.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when activation fails.
    fn activate_application(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError>;
}

/// Identify one accessibility node in a platform-neutral tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeRef {
    index: usize,
}

impl NodeRef {
    /// Create a node reference from its zero-based traversal index.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self { index }
    }

    /// Return the zero-based traversal index.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }
}

/// Hold the attributes that one accessibility node exposes.
///
/// The eight optional strings carry the recovered string attributes; the
/// booleans are tri-state; `actions` is empty when the read fails.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeAttrs {
    /// The `AXRole` value.
    pub role: Option<String>,
    /// The `AXSubrole` value.
    pub subrole: Option<String>,
    /// The `AXTitle` value.
    pub title: Option<String>,
    /// The `AXValue` string value.
    pub value: Option<String>,
    /// The `AXDescription` value.
    pub description: Option<String>,
    /// The `AXHelp` value.
    pub help: Option<String>,
    /// The `AXURL` value.
    pub url: Option<String>,
    /// The `AXIdentifier` value.
    pub identifier: Option<String>,
    /// The `AXEnabled` boolean, when the value is a CFBoolean.
    pub enabled: Option<bool>,
    /// The `AXFocused` boolean, when the value is a CFBoolean.
    pub focused: Option<bool>,
    /// The window-local position as `[x, y]`.
    pub position: Option<[f64; 2]>,
    /// The window-local size as `[width, height]`.
    pub size: Option<[f64; 2]>,
    /// The action names; empty when the action read fails.
    pub actions: Vec<String>,
    /// The `AXFullScreen` boolean for a window node.
    pub fullscreen: Option<bool>,
}

/// Report an accessibility read failure at the seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxError {
    /// A single-attribute read returned the AX error value.
    SingleAttribute,
    /// A multi-attribute read dropped the failed value.
    MultiAttribute,
}

impl fmt::Display for AxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SingleAttribute => {
                formatter.write_str("single-attribute accessibility read failed")
            }
            Self::MultiAttribute => {
                formatter.write_str("multi-attribute accessibility read failed")
            }
        }
    }
}

impl std::error::Error for AxError {}

/// Read per-node accessibility attributes from an `Observation` provider.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ObservationProvider {
    /// Read the attributes of one accessibility node.
    ///
    /// # Errors
    ///
    /// Return [`AxError`] when the platform cannot read the node.
    fn read_node_attrs(&self, node: &NodeRef) -> Result<NodeAttrs, AxError>;

    /// Set the per-call accessibility messaging timeout in seconds.
    fn set_messaging_timeout(&self, seconds: f32);

    /// Classify one running application for Chromium-family routing.
    fn classify_app(&self, pid: i32) -> AppClassification;

    /// Prime Chromium accessibility for one running application.
    fn prime_chromium_ax(&self, pid: i32);

    /// Acquire the accessibility notification monitor for `pid`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the monitor cannot be acquired.
    fn acquire_monitor(&self, pid: i32) -> Result<(), PlatformError>;

    /// Capture one accessibility snapshot for `request`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when capture fails.
    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError>;

    /// Read back the captured frame state for one window.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when readback fails.
    fn readback_capture(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError>;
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
    /// The ISO 8601 UTC last-used timestamp, when requested and available.
    #[serde(
        rename = "last_used_date",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub last_used_date: Option<String>,
    /// The Spotlight use count, when requested and available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_count: Option<i64>,
}

impl AppEntry {
    /// Build an entry from a name, a bundle id and a process id.
    ///
    /// A non-zero pid sets `is_running`. Usage metadata starts absent.
    #[must_use]
    pub fn new(name: impl Into<String>, bundle_id: impl Into<String>, pid: i32) -> Self {
        Self {
            name: name.into(),
            bundle_id: bundle_id.into(),
            pid,
            is_running: pid > 0,
            last_used_date: None,
            use_count: None,
        }
    }

    /// Attach usage metadata to the entry and return it.
    #[must_use]
    pub fn with_usage(mut self, usage: AppUsage) -> Self {
        self.last_used_date = usage.last_used_date;
        self.use_count = usage.use_count;
        self
    }
}

#[cfg(test)]
mod tests;
