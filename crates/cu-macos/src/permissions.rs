// SPDX-License-Identifier: MIT

//! The TCC permission runtime, waiter and OS-aware guide (RT71).
//!
//! The probes never prompt: Accessibility uses `AXIsProcessTrustedWithOptions`
//! with the prompt option false and Screen Recording uses
//! `CGPreflightScreenCaptureAccess`. Every call re-invokes the probe seams, so
//! the runtime never caches a grant for the process lifetime. The waiter polls
//! every 0.5 s, clamps the timeout to 240 s and returns the current values on
//! timeout, never an error.

pub mod reidentity;

use std::fmt;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use cu_core::clock::Clock;

/// The poll interval of the permission waiter (0.5 s).
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// The longest waiter timeout in milliseconds (240 s).
pub const MAX_TIMEOUT_MS: u64 = 240_000;

/// The default waiter timeout in milliseconds (240 s).
pub const DEFAULT_TIMEOUT_MS: u64 = MAX_TIMEOUT_MS;

/// The macOS version that routes the guide to the override pane.
const SYSTEM_APP_PROTECTION_OVERRIDE_VERSION: (u32, u32) = (27, 3);

/// The version reported when `sw_vers` fails, so the guide keeps the override
/// variant and the verified override pane.
const FALLBACK_OS_VERSION: (u32, u32) = SYSTEM_APP_PROTECTION_OVERRIDE_VERSION;

/// The current permission values reported by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionValues {
    /// Whether Accessibility is granted.
    pub accessibility: bool,
    /// Whether Screen Recording is granted.
    pub screen_recording: bool,
}

/// One `permissions.ensure` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnsureRequest {
    /// Whether the caller needs Accessibility.
    pub needs_ax: bool,
    /// Whether the caller needs Screen Recording.
    pub needs_screen: bool,
    /// Whether the caller asks for the Full Disk Access state.
    pub needs_fda: bool,
    /// The waiter timeout in milliseconds; clamped to [`MAX_TIMEOUT_MS`].
    pub timeout_ms: u64,
}

/// The outcome of [`PermissionRuntime::ensure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureOutcome {
    /// Every required permission is granted.
    Satisfied(PermissionValues),
    /// The waiter reached its timeout; the payload is the current values.
    TimedOut(PermissionValues),
}

/// The guide kind requested by `permissions.guide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideKind {
    /// The Accessibility guide.
    Accessibility,
}

impl GuideKind {
    /// Return the wire kind string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
        }
    }

    /// Parse a wire kind string.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "accessibility" => Some(Self::Accessibility),
            _ => None,
        }
    }
}

/// The copy variant the shell renders for the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideVariant {
    /// The legacy Accessibility pane copy (below macOS 27.3).
    LegacyAccessibility,
    /// The System and App Protection Override copy (macOS 27.3 and later).
    SystemAppProtectionOverride,
}

impl GuideVariant {
    /// Return the wire variant string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LegacyAccessibility => "legacy_accessibility",
            Self::SystemAppProtectionOverride => "system_app_protection_override",
        }
    }
}

/// The System Settings pane token the shell opens; never a raw URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidePane {
    /// Privacy and Security, Accessibility.
    Accessibility,
    /// Privacy and Security, System and App Protection Override.
    SystemAppProtectionOverride,
    /// Privacy and Security root; the Q15 fallback.
    PrivacyAndSecurityRoot,
}

impl GuidePane {
    /// Return the wire pane string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::SystemAppProtectionOverride => "system_app_protection_override",
            Self::PrivacyAndSecurityRoot => "privacy_and_security_root",
        }
    }
}

/// One guide result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideResult {
    /// The copy variant.
    pub variant: GuideVariant,
    /// The pane token; never a raw URL.
    pub pane: GuidePane,
    /// The current permission values from the probes.
    pub values: PermissionValues,
}

/// The Full Disk Access state reported by the `~/Library/WebDriver` probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullDiskAccessState {
    /// The directory opened.
    Granted,
    /// The open call returned a permission error.
    Denied,
    /// The directory does not exist yet.
    Absent,
}

impl FullDiskAccessState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::Absent => "absent",
        }
    }
}

/// Why the Full Disk Access probe failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullDiskAccessError {
    /// The platform probe failed with the given errno.
    Platform(i32),
}

impl fmt::Display for FullDiskAccessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform(code) => {
                write!(
                    formatter,
                    "full disk access probe failed with platform error {code}"
                )
            }
        }
    }
}

impl std::error::Error for FullDiskAccessError {}

/// The injected platform seams of [`PermissionRuntime`].
#[derive(Clone)]
pub struct PermissionSeams {
    /// The Accessibility probe; called fresh on every check.
    pub probe_ax: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The Screen Recording probe; called fresh on every check.
    pub probe_screen: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The Full Disk Access probe; called fresh on every check.
    pub probe_fda: Arc<dyn Fn() -> Result<FullDiskAccessState, FullDiskAccessError> + Send + Sync>,
    /// The monotonic clock used by the waiter.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The sleep seam used by the waiter.
    pub sleeper: Arc<dyn Fn(Duration) + Send + Sync>,
    /// The host macOS version `(major, minor)`.
    pub os_version: Arc<dyn Fn() -> (u32, u32) + Send + Sync>,
    /// Whether a shutdown is requested; the waiter stops early when it returns true.
    pub stop: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Whether the override-pane deep link is verified for this host (Q15).
    pub override_pane_verified: bool,
}

impl fmt::Debug for PermissionSeams {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PermissionSeams")
            .field("override_pane_verified", &self.override_pane_verified)
            .finish_non_exhaustive()
    }
}

/// The TCC permission runtime: probes, waiter and OS-aware guide.
#[derive(Clone)]
pub struct PermissionRuntime {
    seams: PermissionSeams,
}

impl fmt::Debug for PermissionRuntime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PermissionRuntime")
            .field("override_pane_verified", &self.seams.override_pane_verified)
            .finish_non_exhaustive()
    }
}

impl PermissionRuntime {
    /// Build the runtime over injected seams.
    #[must_use]
    pub fn with_seams(seams: PermissionSeams) -> Self {
        Self { seams }
    }

    /// Build the runtime over the real macOS probes.
    ///
    /// The Full Disk Access probe reads `HOME` through the shared configuration
    /// seam and opens `~/Library/WebDriver`. The guide version comes from
    /// `/usr/bin/sw_vers -productVersion`, and an unparseable version keeps the
    /// override variant and the verified override pane. The override-pane deep
    /// link is verified on macOS 27.3 and later (Q15 re-resolved, record 28).
    #[must_use]
    pub fn system() -> Self {
        Self::with_seams(system_seams())
    }

    /// Set whether the override-pane deep link is verified for this host.
    #[must_use]
    pub fn with_override_pane_verified(mut self, verified: bool) -> Self {
        self.seams.override_pane_verified = verified;
        self
    }

    /// Return the current permission values. Never prompts and never caches.
    #[must_use]
    pub fn probe(&self) -> PermissionValues {
        PermissionValues {
            accessibility: (self.seams.probe_ax)(),
            screen_recording: (self.seams.probe_screen)(),
        }
    }

    /// Wait for the requested permissions until the timeout elapses.
    ///
    /// The wait condition is
    /// `(!needs_ax || accessibility) && (!needs_screen || screen_recording)`.
    /// Full Disk Access is never a wait condition because it has no prompt.
    /// Every poll calls the probes again. The timeout is clamped to
    /// [`MAX_TIMEOUT_MS`], and the waiter sleeps on the injected sleeper. The
    /// stop seam is checked before and after each sleep; when it returns true
    /// the waiter returns [`EnsureOutcome::TimedOut`] early. On timeout it
    /// returns [`EnsureOutcome::TimedOut`] with the current values, never an
    /// error.
    #[must_use]
    pub fn ensure(&self, request: &EnsureRequest) -> EnsureOutcome {
        let mut values = self.probe();
        if wait_satisfied(request, values) {
            return EnsureOutcome::Satisfied(values);
        }
        let timeout = Duration::from_millis(request.timeout_ms.min(MAX_TIMEOUT_MS));
        let start = self.seams.clock.now();
        loop {
            let elapsed = self.seams.clock.now().saturating_sub(start);
            if elapsed >= timeout || (self.seams.stop)() {
                return EnsureOutcome::TimedOut(values);
            }
            let remaining = timeout.saturating_sub(elapsed);
            (self.seams.sleeper)(POLL_INTERVAL.min(remaining));
            if (self.seams.stop)() {
                return EnsureOutcome::TimedOut(values);
            }
            values = self.probe();
            if wait_satisfied(request, values) {
                return EnsureOutcome::Satisfied(values);
            }
        }
    }

    /// Return the OS-aware guide for `kind` with the current permission values.
    #[must_use]
    pub fn guide(&self, kind: GuideKind) -> GuideResult {
        let (variant, pane) = match kind {
            GuideKind::Accessibility => self.accessibility_guide_route(),
        };
        GuideResult {
            variant,
            pane,
            values: self.probe(),
        }
    }

    /// Return the current Full Disk Access state from the injected probe.
    ///
    /// # Errors
    ///
    /// Return [`FullDiskAccessError::Platform`] when the platform probe fails.
    pub fn full_disk_access(&self) -> Result<FullDiskAccessState, FullDiskAccessError> {
        (self.seams.probe_fda)()
    }

    fn accessibility_guide_route(&self) -> (GuideVariant, GuidePane) {
        if (self.seams.os_version)() < SYSTEM_APP_PROTECTION_OVERRIDE_VERSION {
            return (GuideVariant::LegacyAccessibility, GuidePane::Accessibility);
        }
        let pane = if self.seams.override_pane_verified {
            GuidePane::SystemAppProtectionOverride
        } else {
            GuidePane::PrivacyAndSecurityRoot
        };
        (GuideVariant::SystemAppProtectionOverride, pane)
    }
}

/// Build the real macOS seams with the verified override-pane deep link.
fn system_seams() -> PermissionSeams {
    PermissionSeams {
        probe_ax: Arc::new(crate::ffi::accessibility_trusted_with_options_no_prompt),
        probe_screen: Arc::new(crate::ffi::screen_recording_granted),
        probe_fda: Arc::new(system_full_disk_access),
        clock: Arc::new(crate::ctxmenu::SystemClock),
        sleeper: Arc::new(std::thread::sleep),
        os_version: Arc::new(system_os_version),
        stop: Arc::new(crate::signals::shutdown_requested),
        override_pane_verified: true,
    }
}

/// Return whether the waiter condition is satisfied for `request`.
fn wait_satisfied(request: &EnsureRequest, values: PermissionValues) -> bool {
    let accessibility_ok = !request.needs_ax || values.accessibility;
    let screen_ok = !request.needs_screen || values.screen_recording;
    accessibility_ok && screen_ok
}

/// Probe `path` with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)`.
///
/// `Ok(())` is [`FullDiskAccessState::Granted`], `EPERM` is
/// [`FullDiskAccessState::Denied`] and `ENOENT` is [`FullDiskAccessState::Absent`].
///
/// # Errors
///
/// Return [`FullDiskAccessError::Platform`] for every errno other than `EPERM`
/// and `ENOENT`.
pub fn full_disk_access_probe(path: &Path) -> Result<FullDiskAccessState, FullDiskAccessError> {
    match crate::ffi::open_directory(path) {
        Ok(()) => Ok(FullDiskAccessState::Granted),
        Err(errno) => map_fda_errno(errno),
    }
}

/// Map one raw open errno to the Full Disk Access state.
pub(crate) fn map_fda_errno(errno: i32) -> Result<FullDiskAccessState, FullDiskAccessError> {
    match errno {
        libc::EPERM => Ok(FullDiskAccessState::Denied),
        libc::ENOENT => Ok(FullDiskAccessState::Absent),
        other => Err(FullDiskAccessError::Platform(other)),
    }
}

/// Probe `~/Library/WebDriver` with the open-based Full Disk Access probe.
fn system_full_disk_access() -> Result<FullDiskAccessState, FullDiskAccessError> {
    let Some(home) = cu_core::config::env_value("HOME").filter(|path| !path.is_empty()) else {
        return Err(FullDiskAccessError::Platform(0));
    };
    let directory = Path::new(&home).join("Library").join("WebDriver");
    full_disk_access_probe(&directory)
}

/// Read the macOS version from `/usr/bin/sw_vers` once per process.
fn system_os_version() -> (u32, u32) {
    static VERSION: OnceLock<(u32, u32)> = OnceLock::new();
    *VERSION.get_or_init(read_system_os_version)
}

/// Run `/usr/bin/sw_vers -productVersion` and parse the result.
fn read_system_os_version() -> (u32, u32) {
    Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .and_then(|text| parse_os_version(&text))
        .unwrap_or(FALLBACK_OS_VERSION)
}

/// Parse the first two components of a dotted version string.
fn parse_os_version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    Some((major, minor))
}

#[cfg(test)]
mod tests;
