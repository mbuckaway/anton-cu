// SPDX-License-Identifier: LicenseRef-Proprietary

//! Ordered pid-scoped key batch delivery (RE4 RT39).
//!
//! Each token maps to a key-down then key-up CoreGraphics event specification
//! with the chord's modifier flags. Delivery uses the existing pid-scoped post
//! layer only; no global post, low-level HID call or cursor warp exists here.
//! The exact inter-key gap remains unverified (U-30, `input/key-batch-timing.json`).

use std::fmt;
use std::sync::Arc;

use cu_core::input::press_key::{
    KeyDispatch, KeySpec, Modifiers, OpenPanelBaseline, PressKeyHost, SelectAllOutcome, TextTarget,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

use crate::input::post::EventSpec;

/// The macOS virtual key code for the space key.
pub const KEYCODE_SPACE: u16 = 49;

/// The CoreGraphics event flag for Shift.
pub const FLAG_SHIFT: u64 = 0x0002_0000;

/// The CoreGraphics event flag for Control.
pub const FLAG_CTRL: u64 = 0x0004_0000;

/// The CoreGraphics event flag for Option.
pub const FLAG_ALT: u64 = 0x0008_0000;

/// The CoreGraphics event flag for Command.
pub const FLAG_CMD: u64 = 0x0010_0000;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX attribute that names the focused element.
const FOCUSED_ELEMENT_ATTRIBUTE: &str = "AXFocusedUIElement";

/// The AX attribute that names the element role.
const ROLE_ATTRIBUTE: &str = "AXRole";

/// Report an unsupported key name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeycodeError {
    /// A key name with no known virtual key code.
    UnsupportedKey(String),
}

impl fmt::Display for KeycodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedKey(key) => write!(formatter, "unsupported key: {key}"),
        }
    }
}

impl std::error::Error for KeycodeError {}

impl From<KeycodeError> for PlatformError {
    fn from(_error: KeycodeError) -> Self {
        PlatformError::Unavailable
    }
}

/// Map one lowercased key name to its ANSI virtual key code.
///
/// # Errors
///
/// Return [`KeycodeError::UnsupportedKey`] when the key name has no mapping.
pub fn keycode_for_key(key: &str) -> Result<u16, KeycodeError> {
    let code = match key {
        "space" => KEYCODE_SPACE,
        "return" | "enter" => 36,
        "tab" => 48,
        "escape" | "esc" => 53,
        "delete" | "backspace" => 51,
        "forwarddelete" | "forward_delete" => 117,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
        "home" => 115,
        "end" => 119,
        "pageup" => 116,
        "pagedown" => 121,
        "a" => 0,
        "s" => 1,
        "d" => 2,
        "f" => 3,
        "h" => 4,
        "g" => 5,
        "z" => 6,
        "x" => 7,
        "c" => 8,
        "v" => 9,
        "b" => 11,
        "q" => 12,
        "w" => 13,
        "e" => 14,
        "r" => 15,
        "y" => 16,
        "t" => 17,
        "1" => 18,
        "2" => 19,
        "3" => 20,
        "4" => 21,
        "6" => 22,
        "5" => 23,
        "=" | "+" => 24,
        "9" => 25,
        "7" => 26,
        "-" => 27,
        "8" => 28,
        "0" => 29,
        "]" => 30,
        "o" => 31,
        "u" => 32,
        "[" => 33,
        "i" => 34,
        "p" => 35,
        "l" => 37,
        "j" => 38,
        "'" => 39,
        "k" => 40,
        ";" => 41,
        "\\" => 42,
        "," => 43,
        "/" => 44,
        "n" => 45,
        "m" => 46,
        "." => 47,
        "`" => 50,
        _ => return Err(KeycodeError::UnsupportedKey(key.to_owned())),
    };
    Ok(code)
}

/// Map one modifier set to its CoreGraphics event flags.
#[must_use]
pub fn flags_for(modifiers: &Modifiers) -> u64 {
    let mut flags = 0;
    if modifiers.shift {
        flags |= FLAG_SHIFT;
    }
    if modifiers.ctrl {
        flags |= FLAG_CTRL;
    }
    if modifiers.alt {
        flags |= FLAG_ALT;
    }
    if modifiers.cmd {
        flags |= FLAG_CMD;
    }
    flags
}

/// Build the ordered key-down then key-up event specifications for one chord.
///
/// # Errors
///
/// Return [`KeycodeError::UnsupportedKey`] when the key name has no mapping.
pub(crate) fn key_event_specs(spec: &KeySpec) -> Result<Vec<EventSpec>, KeycodeError> {
    let code = keycode_for_key(&spec.key)?;
    let flags = flags_for(&spec.modifiers);
    Ok(vec![
        EventSpec::Key {
            code,
            key_down: true,
            flags,
        },
        EventSpec::Key {
            code,
            key_down: false,
            flags,
        },
    ])
}

/// Deliver one parsed key token to `pid` through an injected post callback.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, map an unsupported
/// key or a post failure to the platform error seam.
pub(crate) fn deliver_key_with<F>(
    pid: i32,
    dispatch: &KeyDispatch,
    mut post: F,
) -> Result<(), PlatformError>
where
    F: FnMut(i32, &EventSpec) -> Result<(), PlatformError>,
{
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let specs = key_event_specs(&dispatch.spec).map_err(PlatformError::from)?;
    for spec in &specs {
        post(pid, spec)?;
    }
    Ok(())
}

/// Deliver a token batch in order through an injected post callback.
///
/// Return the number of tokens delivered.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, map an unsupported
/// key to [`PlatformError::Unavailable`], or propagate the post failure.
pub(crate) fn deliver_batch_with<F>(
    pid: i32,
    tokens: &[String],
    mut post: F,
) -> Result<usize, PlatformError>
where
    F: FnMut(i32, &EventSpec) -> Result<(), PlatformError>,
{
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let mut delivered = 0;
    for token in tokens {
        let dispatch = KeyDispatch {
            token: token.clone(),
            spec: KeySpec::parse(token),
            background: true,
            panel_baseline: None,
            dispatch_at: None,
        };
        deliver_key_with(pid, &dispatch, &mut post)?;
        delivered += 1;
    }
    Ok(delivered)
}

/// Deliver one parsed key token to `pid` through the pid-scoped post layer.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or
/// [`PlatformError::Unavailable`] when the key or the event cannot be built.
pub fn deliver_key(pid: i32, dispatch: &KeyDispatch) -> Result<(), PlatformError> {
    deliver_key_with(pid, dispatch, |pid, spec| {
        crate::ffi::deliver_spec(pid, spec).map_err(PlatformError::from)
    })
}

/// Deliver a token batch in order to `pid` through the pid-scoped post layer.
///
/// Return the number of tokens delivered.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or
/// [`PlatformError::Unavailable`] when a key or event cannot be built.
pub fn deliver_batch(pid: i32, tokens: &[String]) -> Result<usize, PlatformError> {
    deliver_batch_with(pid, tokens, |pid, spec| {
        crate::ffi::deliver_spec(pid, spec).map_err(PlatformError::from)
    })
}

type BaselineFn = dyn Fn(i32) -> OpenPanelBaseline + Send + Sync;
type MenuFn = dyn Fn(i32, &str) -> Option<OkResult> + Send + Sync;
type FocusFn = dyn Fn(i32) -> Option<TextTarget> + Send + Sync;
type SelectFn = dyn Fn(i32, &TextTarget) -> SelectAllOutcome + Send + Sync;
type PostFn = dyn Fn(i32, &EventSpec) -> Result<(), PlatformError> + Send + Sync;
type RaiseFn = dyn Fn(i32) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacPressKeyHost`].
#[derive(Clone)]
pub(crate) struct PressKeySeams {
    pub(crate) baseline: Arc<BaselineFn>,
    pub(crate) menu: Arc<MenuFn>,
    pub(crate) focus: Arc<FocusFn>,
    pub(crate) select: Arc<SelectFn>,
    pub(crate) post: Arc<PostFn>,
    pub(crate) raise: Arc<RaiseFn>,
}

/// The macOS host that implements the core `press_key` seam.
#[derive(Clone)]
pub struct MacPressKeyHost {
    seams: PressKeySeams,
}

impl fmt::Debug for MacPressKeyHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MacPressKeyHost")
    }
}

impl MacPressKeyHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: PressKeySeams) -> Self {
        Self { seams }
    }
}

impl PressKeyHost for MacPressKeyHost {
    fn capture_open_panel_baseline(&self, pid: i32) -> OpenPanelBaseline {
        (self.seams.baseline)(pid)
    }

    fn menu_command(&self, pid: i32, shortcut: &str) -> Option<OkResult> {
        (self.seams.menu)(pid, shortcut)
    }

    fn focused_text_target(&self, pid: i32) -> Option<TextTarget> {
        (self.seams.focus)(pid)
    }

    fn verified_select_all(&self, pid: i32, target: &TextTarget) -> SelectAllOutcome {
        (self.seams.select)(pid, target)
    }

    fn deliver_key(&self, pid: i32, dispatch: &KeyDispatch) -> Result<(), PlatformError> {
        deliver_key_with(pid, dispatch, |pid, spec| (self.seams.post)(pid, spec))
    }

    fn raise_app(&self, pid: i32) -> Result<(), PlatformError> {
        (self.seams.raise)(pid)
    }
}

fn system_seams() -> PressKeySeams {
    PressKeySeams {
        baseline: Arc::new(|_pid| OpenPanelBaseline::default()),
        menu: Arc::new(|_pid, _shortcut| None),
        focus: Arc::new(system_focused_text_target),
        select: Arc::new(|_pid, _target| SelectAllOutcome::NotVerified),
        post: Arc::new(|pid, spec| {
            crate::ffi::deliver_spec(pid, spec).map_err(PlatformError::from)
        }),
        raise: Arc::new(system_raise_app),
    }
}

fn system_focused_text_target(pid: i32) -> Option<TextTarget> {
    let app = crate::ffi::create_application(pid).ok()?;
    crate::ffi::set_messaging_timeout(&app, AX_TIMEOUT_SECONDS).ok()?;
    let element = crate::ffi::copy_attribute_elements(&app, FOCUSED_ELEMENT_ATTRIBUTE)
        .ok()?
        .into_iter()
        .next()?;
    let role = crate::input::type_text::string_from_raw(
        crate::ffi::copy_attribute_raw(&element, ROLE_ATTRIBUTE).1,
    )?;
    is_text_role(&role).then_some(TextTarget(0))
}

/// Return true when `role` names a text-editing accessibility role.
#[must_use]
pub(crate) fn is_text_role(role: &str) -> bool {
    matches!(role, "AXTextArea" | "AXTextField")
}

fn system_raise_app(pid: i32) -> Result<(), PlatformError> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .ok_or(PlatformError::Unavailable)?;
    raise_outcome(app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows))
}

/// Map the activation request outcome to the platform seam.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] when the system refused the activation.
pub(crate) fn raise_outcome(activated: bool) -> Result<(), PlatformError> {
    if activated {
        Ok(())
    } else {
        Err(PlatformError::Denied)
    }
}

#[cfg(test)]
mod tests;
