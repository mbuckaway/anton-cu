// SPDX-License-Identifier: LicenseRef-Proprietary

//! Ordered pid-scoped key batch delivery (RE4 RT39).
//!
//! Each token maps to a key-down then key-up CoreGraphics event specification
//! with the chord's modifier flags. Delivery uses the existing pid-scoped post
//! layer only; no global post, low-level HID call or cursor warp exists here.
//! Down-to-up holds `KEY_HOLD` (100 ms) and each key-up is followed by
//! `INTER_KEY_GAP` (70 ms), pinned by U-30 (`input/key-batch-timing.json`).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use cu_core::input::press_key::{
    INTER_KEY_GAP, KEY_HOLD, KeyDispatch, KeySpec, Modifiers, OPEN_PANEL_SHORTCUT,
    OpenPanelBaseline, PressKeyHost, SelectAllOutcome, TextTarget, batch_delivery_result,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

use crate::ffi::AxSheetsState;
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

/// The CoreGraphics event flag for Caps Lock.
pub const FLAG_CAPS_LOCK: u64 = 0x0001_0000;

/// The CoreGraphics event flag for Function.
pub const FLAG_FN: u64 = 0x0080_0000;

/// The CoreGraphics event flag preserved on non-key event types.
pub const FLAG_PRESERVE: u64 = 0x0000_0100;

/// The batch inter-key sleep between successful keys (0.04 s).
pub const BATCH_INTER_KEY_GAP: Duration = Duration::from_millis(40);

/// The open-panel witness retry sleep between attempts (0.08 s).
pub const WITNESS_RETRY_DELAY: Duration = Duration::from_millis(80);

/// The witness retry attempt count when a panel was absent.
const WITNESS_ABSENT_ATTEMPTS: usize = 3;

/// The single witness attempt count otherwise.
const WITNESS_SINGLE_ATTEMPTS: usize = 1;

/// The maximum panel-free tree scan depth (`0x100`).
const PANEL_FREE_MAX_DEPTH: usize = 0x100;

/// The maximum menu-tree depth searched for a shortcut.
const MAX_MENU_DEPTH: usize = 8;

/// The verification channel for an unobserved open-panel result.
const VERIFICATION_PANEL: &str = "accessibility_or_screenshot";

/// The effect label for a confirmed open panel.
const EFFECT_PANEL_CONFIRMED: &str = "confirmed";

/// The effect label for an unconfirmed open panel.
const EFFECT_PANEL_UNVERIFIABLE: &str = "unverifiable";

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX attribute that names the focused element.
const FOCUSED_ELEMENT_ATTRIBUTE: &str = "AXFocusedUIElement";

/// The AX attribute that names the element role.
const ROLE_ATTRIBUTE: &str = "AXRole";

/// The AX attribute that names a menu item's command character.
const MENU_CMD_CHAR_ATTRIBUTE: &str = "AXMenuItemCmdChar";

/// The AX attribute that names a menu item's command virtual key.
const MENU_CMD_VIRTUAL_KEY_ATTRIBUTE: &str = "AXMenuItemCmdVirtualKey";

/// The AX attribute that names a menu item's command modifiers.
const MENU_CMD_MODIFIERS_ATTRIBUTE: &str = "AXMenuItemCmdModifiers";

/// The menu item role searched for a shortcut.
const ROLE_MENU_ITEM: &str = "AXMenuItem";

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

/// Report one key DSL parse failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyDslError {
    /// The token contains no key.
    Empty,
    /// The token names only modifiers and no main key.
    OnlyModifiers {
        /// The trimmed lowercased token.
        token: String,
    },
    /// A main key part has no known keycode.
    UnknownKey {
        /// The unknown key part.
        part: String,
        /// The trimmed lowercased token.
        token: String,
    },
    /// A modifier part has no known modifier flag.
    UnknownModifier {
        /// The unknown modifier part.
        part: String,
        /// The trimmed lowercased token.
        token: String,
    },
}

impl fmt::Display for KeyDslError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("empty key DSL"),
            Self::OnlyModifiers { token } => {
                write!(formatter, "`{token}` has only modifiers, no main key")
            }
            Self::UnknownKey { part, token } => {
                write!(formatter, "unknown key `{part}` in `{token}`")
            }
            Self::UnknownModifier { part, token } => {
                write!(formatter, "unknown modifier `{part}` in `{token}`")
            }
        }
    }
}

impl std::error::Error for KeyDslError {}

/// Hold one parsed key chord from the key DSL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedKeyDsl {
    /// The macOS virtual key code.
    pub keycode: u16,
    /// The CoreGraphics modifier flags.
    pub flags: u64,
}

fn is_swift_whitespace(character: char) -> bool {
    character.is_whitespace()
        && !matches!(
            character,
            '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        )
}

fn trimmed_whitespaces(value: &str) -> &str {
    value.trim_matches(is_swift_whitespace)
}

/// Normalize one key DSL token for canonical comparison.
///
/// The result trims whitespace, lowercases, replaces `-` with `+`, drops
/// empty parts, trims each part, maps Command aliases to `cmd`, and sorts
/// modifiers by rank then lexicographically.
#[must_use]
pub fn normalize_key_dsl(value: &str) -> String {
    let lowered = value.trim().to_lowercase().replace('-', "+");
    let mut parts: Vec<String> = lowered
        .split('+')
        .filter(|part| !part.is_empty())
        .map(|part| canonical_modifier(trimmed_whitespaces(part)))
        .collect();
    parts.sort_by(|left, right| {
        modifier_rank(left)
            .cmp(&modifier_rank(right))
            .then_with(|| left.cmp(right))
    });
    parts.join("+")
}

fn canonical_modifier(part: &str) -> String {
    match part {
        "command" | "meta" | "super" | "cmd_l" | "cmd_r" | "super_l" | "super_r" => {
            "cmd".to_owned()
        }
        _ => part.to_owned(),
    }
}

fn modifier_rank(part: &str) -> u8 {
    match part {
        "cmd" | "command" | "meta" | "super" | "cmd_l" | "cmd_r" | "super_l" | "super_r" => 0,
        "shift" | "shift_l" | "shift_r" => 1,
        "opt" | "option" | "alt" | "alt_l" | "alt_r" => 2,
        "ctrl" | "control" | "control_l" | "control_r" => 3,
        _ => 10,
    }
}

fn modifier_flag(part: &str) -> Option<u64> {
    match part {
        "cmd" | "command" | "meta" | "super" | "cmd_l" | "cmd_r" | "super_l" | "super_r" => {
            Some(FLAG_CMD)
        }
        "shift" | "shift_l" | "shift_r" => Some(FLAG_SHIFT),
        "opt" | "option" | "alt" | "alt_l" | "alt_r" => Some(FLAG_ALT),
        "ctrl" | "control" | "control_l" | "control_r" => Some(FLAG_CTRL),
        "fn" => Some(FLAG_FN),
        "capslock" | "caps_lock" => Some(FLAG_CAPS_LOCK),
        _ => None,
    }
}

fn shifted_symbol_code(key: &str) -> Option<u16> {
    let code = match key {
        "!" => 18,
        "@" => 19,
        "#" => 20,
        "$" => 21,
        "%" => 23,
        "^" => 22,
        "&" => 26,
        "*" => 28,
        "(" => 25,
        ")" => 29,
        "+" => 24,
        "_" => 27,
        "{" => 33,
        "}" => 30,
        "|" => 42,
        ":" => 41,
        "\"" => 39,
        "<" => 43,
        ">" => 47,
        "?" => 44,
        "~" => 50,
        _ => return None,
    };
    Some(code)
}

fn keycodes_table(key: &str) -> Option<u16> {
    let code = match key {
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
        "1" | "exclam" => 18,
        "2" | "at" => 19,
        "3" | "numbersign" => 20,
        "4" | "dollar" => 21,
        "6" | "asciicircum" => 22,
        "5" | "percent" => 23,
        "equals" | "=" | "equal" | "plus" => 24,
        "9" | "parenleft" => 25,
        "7" | "ampersand" => 26,
        "minus" | "underscore" | "-" => 27,
        "8" | "asterisk" => 28,
        "0" | "parenright" => 29,
        "rightbracket" | "]" | "bracketright" | "braceright" => 30,
        "o" => 31,
        "u" => 32,
        "leftbracket" | "[" | "bracketleft" | "braceleft" => 33,
        "i" => 34,
        "p" => 35,
        "return" | "enter" | "ret" | "linefeed" => 36,
        "l" => 37,
        "j" => 38,
        "quote" | "'" | "apostrophe" | "quotedbl" => 39,
        "k" => 40,
        "semicolon" | ";" | "colon" => 41,
        "backslash" | "\\" | "bar" => 42,
        "comma" | "," | "less" => 43,
        "slash" | "/" | "question" => 44,
        "n" => 45,
        "m" => 46,
        "period" | "." | "greater" => 47,
        "tab" | "iso_left_tab" => 48,
        "space" | " " => KEYCODE_SPACE,
        "grave" | "`" | "asciitilde" => 50,
        "delete" | "backspace" | "bs" => 51,
        "escape" | "esc" => 53,
        "f17" => 64,
        "kp_decimal" | "numpad_decimal" => 65,
        "kp_multiply" | "numpad_multiply" => 67,
        "kp_plus" | "kp_add" | "numpad_plus" => 69,
        "kp_clear" | "kp_delete" | "numpad_clear" | "clear" => 71,
        "kp_divide" | "numpad_divide" => 75,
        "kp_enter" | "numpad_enter" => 76,
        "kp_minus" | "kp_subtract" | "numpad_minus" => 78,
        "f18" => 79,
        "f19" => 80,
        "kp_equals" | "kp_equal" | "numpad_equals" => 81,
        "kp_0" | "numpad_0" => 82,
        "kp_1" | "numpad_1" => 83,
        "kp_2" | "numpad_2" => 84,
        "kp_3" | "numpad_3" => 85,
        "kp_4" | "numpad_4" => 86,
        "kp_5" | "numpad_5" => 87,
        "kp_6" | "numpad_6" => 88,
        "kp_7" | "numpad_7" => 89,
        "f20" => 90,
        "kp_8" | "numpad_8" => 91,
        "kp_9" | "numpad_9" => 92,
        "f5" => 96,
        "f6" => 97,
        "f7" => 98,
        "f3" => 99,
        "f8" => 100,
        "f9" => 101,
        "f11" => 103,
        "f13" => 105,
        "f16" => 106,
        "f14" => 107,
        "f10" => 109,
        "menu" => 110,
        "f12" => 111,
        "f15" => 113,
        "help" => 114,
        "home" | "begin" => 115,
        "pageup" | "page_up" | "prior" | "pgup" => 116,
        "forwarddelete" | "forward_delete" | "fwddelete" | "del" => 117,
        "f4" => 118,
        "end" => 119,
        "f2" => 120,
        "pagedown" | "page_down" | "next" | "pgdn" | "pgdown" => 121,
        "f1" => 122,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
        _ => return None,
    };
    Some(code)
}

/// Map one lowercased key name to its ANSI virtual key code.
///
/// # Errors
///
/// Return [`KeycodeError::UnsupportedKey`] when the key name has no mapping.
pub fn keycode_for_key(key: &str) -> Result<u16, KeycodeError> {
    keycodes_table(key)
        .or_else(|| shifted_symbol_code(key))
        .ok_or_else(|| KeycodeError::UnsupportedKey(key.to_owned()))
}

/// Parse one key DSL token into its keycode and modifier flags.
///
/// # Errors
///
/// Return [`KeyDslError`] for an empty token, a lone modifier, an unknown key
/// or an unknown modifier.
pub fn parse_key_dsl(token: &str) -> Result<ParsedKeyDsl, KeyDslError> {
    let normalized_token = trimmed_whitespaces(token).to_lowercase();
    if normalized_token.is_empty() {
        return Err(KeyDslError::Empty);
    }
    if normalized_token.chars().count() == 1 {
        if let Some(keycode) = shifted_symbol_code(&normalized_token) {
            return Ok(ParsedKeyDsl {
                keycode,
                flags: FLAG_SHIFT,
            });
        }
        if normalized_token == "-" {
            return Ok(ParsedKeyDsl {
                keycode: 27,
                flags: 0,
            });
        }
    }
    let replaced = normalized_token.replace('-', "+");
    let parts: Vec<&str> = replaced
        .split('+')
        .map(trimmed_whitespaces)
        .filter(|part| !part.is_empty())
        .collect();
    let Some((last, modifiers)) = parts.split_last() else {
        return Err(KeyDslError::Empty);
    };
    if modifiers.is_empty() && modifier_flag(last).is_some() {
        return Err(KeyDslError::OnlyModifiers {
            token: normalized_token,
        });
    }
    let mut flags = 0_u64;
    for part in modifiers {
        let Some(flag) = modifier_flag(part) else {
            return Err(KeyDslError::UnknownModifier {
                part: (*part).to_owned(),
                token: normalized_token,
            });
        };
        flags |= flag;
    }
    let Some(keycode) = keycodes_table(last) else {
        if let Some(keycode) = shifted_symbol_code(last) {
            return Ok(ParsedKeyDsl {
                keycode,
                flags: flags | FLAG_SHIFT,
            });
        }
        return Err(KeyDslError::UnknownKey {
            part: (*last).to_owned(),
            token: normalized_token,
        });
    };
    Ok(ParsedKeyDsl { keycode, flags })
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
    let shift = if shifted_symbol_code(&spec.key).is_some() {
        FLAG_SHIFT
    } else {
        0
    };
    let flags = flags_for(&spec.modifiers) | shift;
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
/// Posts key-down, sleeps `KEY_HOLD`, posts key-up, then sleeps `INTER_KEY_GAP`
/// through the injected sleep callback.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, map an unsupported
/// key or a post failure to the platform error seam.
pub(crate) fn deliver_key_with<F, S>(
    pid: i32,
    dispatch: &KeyDispatch,
    mut post: F,
    mut sleep: S,
) -> Result<(), PlatformError>
where
    F: FnMut(i32, &EventSpec) -> Result<(), PlatformError>,
    S: FnMut(Duration),
{
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let specs = key_event_specs(&dispatch.spec).map_err(PlatformError::from)?;
    for spec in &specs {
        post(pid, spec)?;
        let pause = match spec {
            EventSpec::Key { key_down: true, .. } => KEY_HOLD,
            _ => INTER_KEY_GAP,
        };
        sleep(pause);
    }
    Ok(())
}

/// Hold one menu item's shortcut attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuShortcutAttributes {
    /// The `AXMenuItemCmdChar` character value.
    pub cmd_char: Option<String>,
    /// The `AXMenuItemCmdVirtualKey` key code value.
    pub virtual_key: Option<u16>,
    /// The `AXMenuItemCmdModifiers` modifier bitmask.
    pub modifiers: Option<i64>,
}

fn normalized_menu_cmd_char(cmd_char: Option<&str>) -> Option<String> {
    let trimmed = cmd_char?.trim();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    chars
        .next()
        .is_none()
        .then(|| first.to_lowercase().collect())
}

fn menu_modifiers_match(item_modifiers: i64, flags: u64) -> bool {
    if item_modifiers < 0 {
        return false;
    }
    let mut expected = 0_i64;
    if flags & FLAG_SHIFT != 0 {
        expected |= 1;
    }
    if flags & FLAG_ALT != 0 {
        expected |= 2;
    }
    if flags & FLAG_CTRL != 0 {
        expected |= 4;
    }
    if flags & FLAG_CMD == 0 {
        expected |= 8;
    }
    (item_modifiers & 15) == expected
}

/// Return whether one menu item shortcut matches the requested key code and
/// modifier flags.
#[must_use]
pub fn menu_shortcut_matches(
    attributes: &MenuShortcutAttributes,
    keycode: u16,
    flags: u64,
) -> bool {
    let item_keycode = match attributes.virtual_key {
        Some(code) => Some(code),
        None => normalized_menu_cmd_char(attributes.cmd_char.as_deref())
            .and_then(|character| keycode_for_key(&character).ok()),
    };
    item_keycode == Some(keycode) && menu_modifiers_match(attributes.modifiers.unwrap_or(0), flags)
}

fn find_menu_item_with<H: Clone>(
    node: &H,
    remaining_depth: usize,
    keycode: u16,
    flags: u64,
    children: &dyn Fn(&H) -> Vec<H>,
    role: &dyn Fn(&H) -> Option<String>,
    shortcut: &dyn Fn(&H) -> MenuShortcutAttributes,
) -> Option<H> {
    if remaining_depth == 0 {
        return None;
    }
    if role(node).as_deref() == Some(ROLE_MENU_ITEM)
        && menu_shortcut_matches(&shortcut(node), keycode, flags)
    {
        return Some(node.clone());
    }
    children(node).iter().find_map(|child| {
        find_menu_item_with(
            child,
            remaining_depth - 1,
            keycode,
            flags,
            children,
            role,
            shortcut,
        )
    })
}

/// Search a menu tree for the item matching `keycode` and `flags`.
pub fn find_menu_shortcut_with<H: Clone>(
    root: H,
    keycode: u16,
    flags: u64,
    children: impl Fn(&H) -> Vec<H>,
    role: impl Fn(&H) -> Option<String>,
    shortcut: impl Fn(&H) -> MenuShortcutAttributes,
) -> Option<H> {
    find_menu_item_with(
        &root,
        MAX_MENU_DEPTH,
        keycode,
        flags,
        &children,
        &role,
        &shortcut,
    )
}

/// Parse `shortcut` and press the matching menu item through injected lookups.
///
/// Return `None` when the shortcut parses but no menu item matches. A parse
/// error or a press failure returns a failing `OkResult`.
pub fn dispatch_menu_command_with<F, P>(
    _pid: i32,
    shortcut: &str,
    find_item: F,
    press: P,
) -> Option<OkResult>
where
    F: FnOnce(u16, u64) -> Option<u64>,
    P: FnOnce(u64) -> Result<(), PlatformError>,
{
    let parsed = match parse_key_dsl(shortcut) {
        Ok(parsed) => parsed,
        Err(error) => return Some(failure_result(error.to_string())),
    };
    let item = find_item(parsed.keycode, parsed.flags)?;
    match press(item) {
        Ok(()) => Some(crate::input::secondary_action::confirmed_menu_result()),
        Err(error) => Some(failure_result(error.to_string())),
    }
}

/// Hold the injected callbacks for one open-panel baseline capture.
pub(crate) struct BaselineBackend<'a> {
    pub(crate) gate: &'a dyn Fn(i32, u32) -> bool,
    pub(crate) window: &'a dyn Fn(i32, u32) -> Option<u64>,
    pub(crate) sheets: &'a dyn Fn(u64) -> AxSheetsState,
    pub(crate) children: &'a dyn Fn(u64) -> Vec<u64>,
    pub(crate) register: &'a dyn Fn(u64, i32, u32) -> u64,
    pub(crate) log: &'a dyn Fn(&str),
}

/// Return whether the bounded accessibility subtree is proven panel free.
///
/// The scan accepts only nodes whose `AXSheets` state is empty and refuses a
/// depth-exhausted branch instead of claiming it is free.
#[must_use]
pub(crate) fn native_window_is_panel_free_with<H: Clone>(
    node: &H,
    depth: usize,
    children: &dyn Fn(&H) -> Vec<H>,
    sheets: &dyn Fn(&H) -> AxSheetsState,
) -> bool {
    if depth == 0 {
        return false;
    }
    if sheets(node) != AxSheetsState::Empty {
        return false;
    }
    let kids = children(node);
    if kids.is_empty() {
        return true;
    }
    kids.iter()
        .all(|child| native_window_is_panel_free_with(child, depth - 1, children, sheets))
}

/// Capture an open-panel baseline for a `cmd+o` single-key press.
///
/// Return `None` when the shortcut is not `cmd+o`, the window id is absent or
/// zero, the gate fails, the window is missing, sheets are present or invalid,
/// or the native tree is not proven panel free.
#[must_use]
pub(crate) fn capture_open_panel_baseline_with(
    shortcut: &str,
    pid: i32,
    window_id: Option<u32>,
    backend: &BaselineBackend<'_>,
) -> Option<OpenPanelBaseline> {
    if normalize_key_dsl(shortcut) != OPEN_PANEL_SHORTCUT {
        return None;
    }
    let window_id = window_id?;
    if window_id == 0 || !(backend.gate)(pid, window_id) {
        return None;
    }
    let handle = (backend.window)(pid, window_id)?;
    let sheets = |node: &u64| (backend.sheets)(*node);
    let children = |node: &u64| (backend.children)(*node);
    match (backend.sheets)(handle) {
        AxSheetsState::Empty => {
            if native_window_is_panel_free_with(&handle, PANEL_FREE_MAX_DEPTH, &children, &sheets) {
                (backend.log)(&format!("open-panel-baseline window={window_id} captured"));
                let token = (backend.register)(handle, pid, window_id);
                Some(OpenPanelBaseline(token))
            } else {
                (backend.log)(&format!(
                    "open-panel-baseline window={window_id} native-tree-not-proven-free"
                ));
                None
            }
        }
        AxSheetsState::PresentOrInvalid => {
            (backend.log)(&format!(
                "open-panel-baseline window={window_id} sheets=present-or-invalid"
            ));
            None
        }
        AxSheetsState::Error(code) => {
            (backend.log)(&format!(
                "open-panel-baseline window={window_id} sheets-error={code}"
            ));
            None
        }
    }
}

/// Compare a fresh window handle to the captured baseline handle.
pub fn baseline_still_matches_with(
    window_id: u32,
    fresh: Option<u64>,
    baseline: u64,
    log: &dyn Fn(&str),
) -> bool {
    let Some(fresh_handle) = fresh else {
        log(&format!(
            "open-panel-baseline window={window_id} recheck=unavailable"
        ));
        return false;
    };
    let same = fresh_handle == baseline;
    let word = if same { "same" } else { "different" };
    log(&format!(
        "open-panel-baseline window={window_id} recheck={word}"
    ));
    same
}

/// Hold one observed open-panel witness result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelObservation {
    /// The window that hosts the observed panel, when known.
    pub host: Option<u32>,
    /// Whether a native file panel was observed.
    pub observed: bool,
}

/// Hold the injected inputs for open-panel result verification.
pub struct PanelVerifyInputs<'a> {
    /// The raw key token string.
    pub keys: &'a str,
    /// The requested window id, when present.
    pub window_id: Option<u32>,
    /// Whether the baseline proved the panel was absent before the press.
    pub panel_was_absent: bool,
    /// Recheck whether the baseline window handle is unchanged.
    pub baseline_still_matches: &'a dyn Fn() -> bool,
    /// Observe the native panel for one window.
    pub observe: &'a dyn Fn(u32) -> Option<PanelObservation>,
    /// Wait between witness attempts.
    pub sleep: &'a dyn Fn(Duration),
    /// Write one debug log line.
    pub log: &'a dyn Fn(&str),
}

/// Log the open-panel witness line for a normalized `cmd+o` press.
pub fn log_open_panel_witness(
    keys: &str,
    window_id: Option<u32>,
    panel_was_absent: bool,
    delivered: bool,
    log: &dyn Fn(&str),
) {
    if normalize_key_dsl(keys) == OPEN_PANEL_SHORTCUT {
        log(&format!(
            "open-panel-witness window={} absent={panel_was_absent} delivered={delivered}",
            window_id.unwrap_or_default()
        ));
    }
}

fn active_panel_window_id(result: &OkResult, inputs: &PanelVerifyInputs<'_>) -> Option<u32> {
    if !result.ok || normalize_key_dsl(inputs.keys) != OPEN_PANEL_SHORTCUT {
        return None;
    }
    inputs.window_id.filter(|id| *id != 0)
}

fn panel_attempts(result: &OkResult, panel_was_absent: bool) -> usize {
    if panel_was_absent && result.verified != Some(true) {
        WITNESS_ABSENT_ATTEMPTS
    } else {
        WITNESS_SINGLE_ATTEMPTS
    }
}

fn observe_panel(
    window_id: u32,
    attempts: usize,
    inputs: &PanelVerifyInputs<'_>,
) -> Option<PanelObservation> {
    let mut last: Option<PanelObservation> = None;
    for attempt in 1..=attempts {
        let observed = (inputs.observe)(window_id);
        let host = observed.and_then(|value| value.host).unwrap_or_default();
        let seen = observed.is_some_and(|value| value.observed);
        (inputs.log)(&format!(
            "open-panel-witness window={window_id} attempt={attempt} host={host} observed={seen}"
        ));
        if seen {
            last = observed;
            break;
        }
        if attempt < attempts {
            (inputs.sleep)(WITNESS_RETRY_DELAY);
        }
    }
    last
}

fn unconfirmed_panel_result(mut result: OkResult) -> OkResult {
    if result.verified == Some(true) {
        return result;
    }
    result.verified = Some(false);
    result.effect = Some(EFFECT_PANEL_UNVERIFIABLE.to_owned());
    result.verification_required = Some(VERIFICATION_PANEL.to_owned());
    let suffix =
        "open-panel result is unconfirmed; re-observe before continuing; do not repeat cmd+o";
    result.message = Some(match result.message {
        Some(existing) => format!("{existing}; {suffix}"),
        None => suffix.to_owned(),
    });
    result
}

fn apply_panel_observation(
    result: &OkResult,
    window_id: u32,
    observation: Option<PanelObservation>,
    inputs: &PanelVerifyInputs<'_>,
) -> OkResult {
    let Some(observation) = observation else {
        return unconfirmed_panel_result(result.clone());
    };
    if let Some(host) = observation.host {
        if host != window_id {
            let mut copy = result.clone();
            copy.verified = Some(false);
            copy.effect = Some(EFFECT_PANEL_UNVERIFIABLE.to_owned());
            copy.verification_required = Some(VERIFICATION_PANEL.to_owned());
            copy.message = Some(format!(
                "open panel is attached to window {host}, not requested window {window_id}; re-observe that window before continuing; do not repeat cmd+o"
            ));
            return copy;
        }
    }
    let window_matches = result.window_id.is_none_or(|id| id == i64::from(window_id));
    let guard_allows = result.user_intervened != Some(true)
        && result.used_backend.as_deref() != Some("pending_editor_write_guard");
    if inputs.panel_was_absent
        && guard_allows
        && window_matches
        && (inputs.baseline_still_matches)()
    {
        let mut copy = result.clone();
        copy.verified = Some(true);
        copy.effect = Some(EFFECT_PANEL_CONFIRMED.to_owned());
        copy.verification_required = None;
        copy.message = Some(format!(
            "new native file panel observed on requested window {window_id}"
        ));
        return copy;
    }
    unconfirmed_panel_result(result.clone())
}

/// Verify the open-panel result of a single `cmd+o` press.
///
/// A result that is not a successful `cmd+o` press with a non-zero window id
/// returns unchanged.
#[must_use]
pub fn verify_explicit_open_panel_result(
    result: &OkResult,
    inputs: &PanelVerifyInputs<'_>,
) -> OkResult {
    let Some(window_id) = active_panel_window_id(result, inputs) else {
        return result.clone();
    };
    let attempts = panel_attempts(result, inputs.panel_was_absent);
    let observation = observe_panel(window_id, attempts, inputs);
    apply_panel_observation(result, window_id, observation, inputs)
}

/// Hold the injected reads and write for one verified Select All.
pub(crate) struct SelectAllBackend<'a> {
    pub(crate) read_value: &'a dyn Fn(&TextTarget) -> Option<String>,
    pub(crate) read_range: &'a dyn Fn(&TextTarget) -> Option<(usize, usize)>,
    pub(crate) write_range: &'a dyn Fn(&TextTarget, usize, usize) -> Result<(), PlatformError>,
}

/// Return whether a selection range covers the entire UTF-16 value.
#[must_use]
pub fn selection_covers_entire_value(location: usize, length: usize, value: &str) -> bool {
    location == 0 && length == value.encode_utf16().count()
}

/// Perform and verify Select All through injected AX reads and writes.
pub(crate) fn verified_select_all_with(
    target: &TextTarget,
    backend: &SelectAllBackend<'_>,
) -> SelectAllOutcome {
    let Some(value) = (backend.read_value)(target) else {
        return SelectAllOutcome::NotVerified;
    };
    if let Some((location, length)) = (backend.read_range)(target) {
        if selection_covers_entire_value(location, length, &value) {
            return SelectAllOutcome::Verified;
        }
    }
    let length = value.encode_utf16().count();
    if (backend.write_range)(target, 0, length).is_err() {
        return SelectAllOutcome::NotVerified;
    }
    match (backend.read_range)(target) {
        Some((location, selected)) if selection_covers_entire_value(location, selected, &value) => {
            SelectAllOutcome::Verified
        }
        Some(_) | None => SelectAllOutcome::NotVerified,
    }
}

/// Hold the injected per-token delivery callbacks for one key batch.
pub struct BatchDeliverySeams<'a> {
    /// Deliver one token.
    pub deliver: &'a mut dyn FnMut(&str) -> OkResult,
    /// Wait between successful keys.
    pub sleep: &'a mut dyn FnMut(Duration),
    /// Poll cancellation before each key.
    pub is_cancelled: &'a dyn Fn() -> bool,
}

fn failure_result(error: String) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error);
    result
}

fn empty_result(ok: bool) -> OkResult {
    OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok,
        error: None,
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    }
}

fn batch_success_result(tokens: &[String], verified: bool) -> OkResult {
    if !verified {
        return batch_delivery_result(tokens);
    }
    let mut result = empty_result(true);
    result.verified = Some(true);
    result.message = Some(format!(
        "delivered {} keys in order: {}",
        tokens.len(),
        tokens.join(" ")
    ));
    result
}

/// Deliver `tokens` in order with the 0.04 s inter-key sleep, cancellation
/// checks and the documented failure and sentinel messages.
#[must_use]
pub fn deliver_key_batch_with(tokens: &[String], seams: &mut BatchDeliverySeams<'_>) -> OkResult {
    let total = tokens.len();
    let mut verified = false;
    for (index, token) in tokens.iter().enumerate() {
        if (seams.is_cancelled)() {
            let message = if index == 0 {
                format!("stopped before key 1/{total}; no keys were delivered")
            } else {
                format!(
                    "stopped before key {}/{total} ({}/{total} delivered); earlier keys were not rolled back",
                    index + 1,
                    index
                )
            };
            return failure_result(message);
        }
        let result = (seams.deliver)(token);
        if !result.ok {
            let error = result.error.unwrap_or_else(|| "failed".to_owned());
            if error == "unverifiable" || error == "pending_editor_write_guard" {
                return failure_result(format!(
                    "key batch stopped at {}/{total}; remaining keys were not delivered",
                    index + 1
                ));
            }
            let key_message = format!("key {}/{total} \"{token}\": {error}", index + 1);
            let message = if index > 0 {
                format!(
                    "delivered {index}/{total} keys before failure; earlier keys were not rolled back; {key_message}"
                )
            } else {
                key_message
            };
            return failure_result(message);
        }
        verified = result.verified == Some(true);
        if index + 1 < total {
            (seams.sleep)(BATCH_INTER_KEY_GAP);
        }
    }
    batch_success_result(tokens, verified)
}

type BaselineFn = dyn Fn(i32) -> OpenPanelBaseline + Send + Sync;
type MenuFn = dyn Fn(i32, &str) -> Option<OkResult> + Send + Sync;
type FocusFn = dyn Fn(i32) -> Option<TextTarget> + Send + Sync;
type SelectFn = dyn Fn(i32, &TextTarget) -> SelectAllOutcome + Send + Sync;
type PostFn = dyn Fn(i32, &EventSpec) -> Result<(), PlatformError> + Send + Sync;
type RaiseFn = dyn Fn(i32) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacPressKeyHost`].
///
/// These fields are callback values supplied to the adapter rather than test
/// doubles of a trait; the mockall-mocked I/O boundary is the core
/// `PressKeyHost` trait in `cu-core` (including the mid-batch cancellation
/// test that requires a sequenced callback), so the adapter tests inject
/// closure values instead of a `mockall` mock.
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
        deliver_key_with(
            pid,
            dispatch,
            |pid, spec| (self.seams.post)(pid, spec),
            std::thread::sleep,
        )
    }

    fn raise_app(&self, pid: i32) -> Result<(), PlatformError> {
        (self.seams.raise)(pid)
    }
}

fn system_seams() -> PressKeySeams {
    PressKeySeams {
        baseline: Arc::new(system_capture_open_panel_baseline),
        menu: Arc::new(system_menu_command),
        focus: Arc::new(system_focused_text_target),
        select: Arc::new(system_verified_select_all),
        post: Arc::new(system_post_event),
        raise: Arc::new(system_raise_app),
    }
}

fn system_post_event(pid: i32, spec: &EventSpec) -> Result<(), PlatformError> {
    // The unicodeStringForVirtualKey table is not in the p4 notes, so the
    // keycode-only pid-scoped event is posted without a guessed unicode string.
    crate::ffi::deliver_spec(pid, spec).map_err(PlatformError::from)
}

#[derive(Debug, Default)]
struct BaselineRegistry {
    next_token: u64,
    handles: HashMap<u64, u64>,
}

fn baseline_registry() -> &'static Mutex<BaselineRegistry> {
    static REGISTRY: OnceLock<Mutex<BaselineRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(BaselineRegistry::default()))
}

fn register_baseline(handle: u64, _pid: i32, _window_id: u32) -> u64 {
    let mut registry = baseline_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    registry.next_token = registry.next_token.saturating_add(1);
    let token = registry.next_token;
    registry.handles.insert(token, handle);
    token
}

/// Return the stored window handle for one captured open-panel baseline.
#[must_use]
pub fn baseline_window_handle(baseline: OpenPanelBaseline) -> Option<u64> {
    baseline_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .handles
        .get(&baseline.0)
        .copied()
}

fn system_panel_window_id(pid: i32) -> Option<u32> {
    let app = crate::ffi::create_application(pid).ok()?;
    crate::ffi::set_messaging_timeout(&app, AX_TIMEOUT_SECONDS).ok()?;
    let focused = crate::ffi::copy_attribute_elements(&app, "AXFocusedWindow")
        .ok()
        .and_then(|elements| elements.into_iter().next())
        .and_then(|element| crate::ffi::element_window_id(&element).ok());
    match focused {
        Some(window_id) => Some(window_id),
        None => crate::ffi::copy_window_elements(pid, AX_TIMEOUT_SECONDS)
            .ok()?
            .into_iter()
            .next()
            .and_then(|element| crate::ffi::element_window_id(&element).ok()),
    }
}

fn system_capture_open_panel_baseline(pid: i32) -> OpenPanelBaseline {
    // The core trait passes only the pid; the host captures the focused (or
    // first) AX window and applies the documented cmd+o baseline checks.
    let Some(window_id) = system_panel_window_id(pid) else {
        return OpenPanelBaseline::default();
    };
    let gate = |pid: i32, _window: u32| crate::ffi::running_application_exists(pid);
    let window = |pid: i32, window_id: u32| {
        crate::ffi::find_window_element(pid, window_id, AX_TIMEOUT_SECONDS)
            .map(crate::ffi::intern_element)
    };
    let sheets = |handle: u64| {
        crate::ffi::element_by_handle(handle).map_or(AxSheetsState::Error(-1), |element| {
            crate::ffi::sheets_state(&element)
        })
    };
    let children = |handle: u64| {
        crate::ffi::element_by_handle(handle)
            .and_then(|element| crate::ffi::copy_children(&element).ok())
            .map(|elements| {
                elements
                    .into_iter()
                    .map(crate::ffi::intern_element)
                    .collect()
            })
            .unwrap_or_default()
    };
    let register =
        |handle: u64, pid: i32, window_id: u32| register_baseline(handle, pid, window_id);
    let log = |_message: &str| {};
    let backend = BaselineBackend {
        gate: &gate,
        window: &window,
        sheets: &sheets,
        children: &children,
        register: &register,
        log: &log,
    };
    capture_open_panel_baseline_with(OPEN_PANEL_SHORTCUT, pid, Some(window_id), &backend)
        .unwrap_or_default()
}

fn system_menu_command(pid: i32, shortcut: &str) -> Option<OkResult> {
    dispatch_menu_command_with(
        pid,
        shortcut,
        |keycode, flags| system_menu_item_for_shortcut(pid, keycode, flags),
        |handle| {
            let element =
                crate::ffi::element_by_handle(handle).ok_or(PlatformError::Unavailable)?;
            crate::ffi::perform_action(&element, "AXPress").map_err(PlatformError::from)
        },
    )
}

fn system_menu_item_for_shortcut(pid: i32, keycode: u16, flags: u64) -> Option<u64> {
    let app = crate::ffi::create_application(pid).ok()?;
    crate::ffi::set_messaging_timeout(&app, AX_TIMEOUT_SECONDS).ok()?;
    let menu_bar = crate::ffi::copy_attribute_elements(&app, "AXMenuBar")
        .ok()?
        .into_iter()
        .next()?;
    let root = crate::ffi::intern_element(menu_bar);
    let children = |handle: &u64| -> Vec<u64> {
        crate::ffi::element_by_handle(*handle)
            .and_then(|element| crate::ffi::copy_children(&element).ok())
            .map(|elements| {
                elements
                    .into_iter()
                    .map(crate::ffi::intern_element)
                    .collect()
            })
            .unwrap_or_default()
    };
    let role = |handle: &u64| -> Option<String> {
        crate::ffi::element_by_handle(*handle).and_then(|element| {
            crate::input::type_text::string_from_raw(
                crate::ffi::copy_attribute_raw(&element, ROLE_ATTRIBUTE).1,
            )
        })
    };
    let shortcut = |handle: &u64| -> MenuShortcutAttributes {
        let Some(element) = crate::ffi::element_by_handle(*handle) else {
            return MenuShortcutAttributes::default();
        };
        let read = |attribute: &str| {
            crate::input::type_text::string_from_raw(
                crate::ffi::copy_attribute_raw(&element, attribute).1,
            )
        };
        MenuShortcutAttributes {
            cmd_char: read(MENU_CMD_CHAR_ATTRIBUTE),
            virtual_key: read(MENU_CMD_VIRTUAL_KEY_ATTRIBUTE).and_then(|value| value.parse().ok()),
            modifiers: read(MENU_CMD_MODIFIERS_ATTRIBUTE).and_then(|value| value.parse().ok()),
        }
    };
    find_menu_shortcut_with(root, keycode, flags, children, role, shortcut)
}

fn system_verified_select_all(_pid: i32, target: &TextTarget) -> SelectAllOutcome {
    let Some(element) = crate::ffi::element_by_handle(target.0) else {
        return SelectAllOutcome::NotVerified;
    };
    let read_value = |_target: &TextTarget| crate::ffi::read_ax_string(&element);
    let read_range = |_target: &TextTarget| crate::ffi::copy_selected_text_range(&element);
    let write_range =
        |_target: &TextTarget, location: usize, length: usize| -> Result<(), PlatformError> {
            let location = isize::try_from(location).map_err(|_| PlatformError::Unavailable)?;
            let length = isize::try_from(length).map_err(|_| PlatformError::Unavailable)?;
            crate::ffi::set_selected_text_range(&element, location, length)
                .map_err(PlatformError::from)
        };
    let backend = SelectAllBackend {
        read_value: &read_value,
        read_range: &read_range,
        write_range: &write_range,
    };
    verified_select_all_with(target, &backend)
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
    is_text_role(&role).then(|| TextTarget(crate::ffi::intern_element(element)))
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
