// SPDX-License-Identifier: LicenseRef-Proprietary

//! The secure-input probe contract and no-text write rule (RT80).
//!
//! The macOS probe reads the `kCGSSessionSecureInputPID` entry of the GUI
//! session dictionary (`MacCapture.SecureInputProbing` /
//! `SystemSecureInputProbe.ownerPID()`). The default unit tests inject a mock
//! probe, so they need no TCC, GUI session or platform call.
//!
//! The shipped privacy rule from U-42 is fixed: a keyboard event with
//! `secure_input: true` carries no text value and no key identity.
//! [`secure_input_text_payload`] and [`secure_input_key_payload`] apply that
//! rule at the single write boundary; the `secureInput` flag and the event
//! structure remain.

use super::event::{EventKind, is_keyboard_kind};

/// The CoreGraphics session dictionary key naming the secure-input owner pid.
pub const SECURE_INPUT_PID_KEY: &str = "kCGSSessionSecureInputPID";

/// Read the process id that currently owns secure keyboard input.
///
/// The Swift `MacCapture.SecureInputProbing` protocol maps to this trait, and
/// `ownerPID()` maps to [`SecureInputProbe::owner_pid`]. Secure input is
/// system-wide: while [`SecureInputProbe::owner_pid`] returns `Some`, the
/// recording pipeline stamps `secureInput:true` on events and strips keyboard
/// text regardless of the event target pid (see `recording/secure-input.json`).
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait SecureInputProbe: Send + Sync {
    /// Return the owning process id, or `None` when no process owns secure input.
    fn owner_pid(&self) -> Option<i32>;

    /// Return whether `pid` currently owns secure input.
    fn is_secure_input_owner(&self, pid: i32) -> bool;
}

/// Return whether the secure-input rule covers `kind`.
fn secure_input_redacts(kind: EventKind, secure_input: Option<bool>) -> bool {
    secure_input == Some(true) && is_keyboard_kind(kind)
}

/// Apply the secure-input no-text rule to a write-path text payload.
///
/// A keyboard event with `secure_input == Some(true)` returns `None`; every
/// other case returns the supplied value unchanged.
#[must_use]
pub fn secure_input_text_payload(
    kind: EventKind,
    secure_input: Option<bool>,
    value: Option<String>,
) -> Option<String> {
    if secure_input_redacts(kind, secure_input) {
        return None;
    }
    value
}

/// Apply the secure-input no-key rule to a write-path key payload.
///
/// A keyboard event with `secure_input == Some(true)` returns `None`; every
/// other case returns the supplied key unchanged.
#[must_use]
pub fn secure_input_key_payload(
    kind: EventKind,
    secure_input: Option<bool>,
    key: Option<String>,
) -> Option<String> {
    if secure_input_redacts(kind, secure_input) {
        return None;
    }
    key
}

#[cfg(test)]
mod tests;
