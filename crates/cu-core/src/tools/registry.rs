// SPDX-License-Identifier: LicenseRef-Proprietary

//! Tag-order dispatch and catalog-order metadata for the frozen tool surface.
//!
//! The tag order is the wire enum order that dispatch reads. The catalog
//! order is the listing order for metadata only; it never selects a handler.

use std::fmt;

/// The 21 tool names in tag (`methodsInEnumOrder`) order.
pub const TAG_ORDER: [&str; 21] = [
    "list_apps",
    "list_windows",
    "get_window",
    "launch_app",
    "get_app_state",
    "get_window_state",
    "activate_window",
    "click",
    "type_text",
    "press_key",
    "scroll",
    "set_value",
    "perform_secondary_action",
    "select_text",
    "drag",
    "paste",
    "drag_paths",
    "debug_tap",
    "subscribe_system_state",
    "get_system_state",
    "unsubscribe_system_state",
];

/// The 20 tool names that the release method list exposes, in tag order.
///
/// RD-19/D-22: `debug_tap` is absent unless the `debug-tap` feature is on.
pub const RELEASE_TAG_ORDER: [&str; 20] = [
    "list_apps",
    "list_windows",
    "get_window",
    "launch_app",
    "get_app_state",
    "get_window_state",
    "activate_window",
    "click",
    "type_text",
    "press_key",
    "scroll",
    "set_value",
    "perform_secondary_action",
    "select_text",
    "drag",
    "paste",
    "drag_paths",
    "subscribe_system_state",
    "get_system_state",
    "unsubscribe_system_state",
];

/// Return the tool names in tag order for one `debug_tap` feature state.
#[must_use]
pub const fn methods(debug_tap_enabled: bool) -> &'static [&'static str] {
    if debug_tap_enabled {
        &TAG_ORDER
    } else {
        &RELEASE_TAG_ORDER
    }
}

/// Return the active tool names in tag order.
#[must_use]
pub const fn active_methods() -> &'static [&'static str] {
    methods(super::debug_tap::available())
}

/// The 21 tool names in catalog (`tools`) listing order.
pub const CATALOG_ORDER: [&str; 21] = [
    "list_apps",
    "list_windows",
    "get_window",
    "launch_app",
    "get_app_state",
    "get_window_state",
    "activate_window",
    "click",
    "type_text",
    "paste",
    "press_key",
    "scroll",
    "set_value",
    "perform_secondary_action",
    "select_text",
    "drag",
    "drag_paths",
    "subscribe_system_state",
    "get_system_state",
    "unsubscribe_system_state",
    "debug_tap",
];

/// The tag that marks an unknown tool name in the 0.7.10 contract.
pub const UNKNOWN_TOOL_SENTINEL: u8 = 0x15;

/// One frozen tool tag, in tag order 0..=20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ToolTag {
    /// Tag 0.
    ListApps = 0,
    /// Tag 1.
    ListWindows = 1,
    /// Tag 2.
    GetWindow = 2,
    /// Tag 3.
    LaunchApp = 3,
    /// Tag 4.
    GetAppState = 4,
    /// Tag 5.
    GetWindowState = 5,
    /// Tag 6.
    ActivateWindow = 6,
    /// Tag 7.
    Click = 7,
    /// Tag 8.
    TypeText = 8,
    /// Tag 9.
    PressKey = 9,
    /// Tag 10.
    Scroll = 10,
    /// Tag 11.
    SetValue = 11,
    /// Tag 12.
    PerformSecondaryAction = 12,
    /// Tag 13.
    SelectText = 13,
    /// Tag 14.
    Drag = 14,
    /// Tag 15.
    Paste = 15,
    /// Tag 16.
    DragPaths = 16,
    /// Tag 17.
    DebugTap = 17,
    /// Tag 18.
    SubscribeSystemState = 18,
    /// Tag 19.
    GetSystemState = 19,
    /// Tag 20.
    UnsubscribeSystemState = 20,
}

impl ToolTag {
    /// Every tag in tag order.
    pub const ALL: [Self; 21] = [
        Self::ListApps,
        Self::ListWindows,
        Self::GetWindow,
        Self::LaunchApp,
        Self::GetAppState,
        Self::GetWindowState,
        Self::ActivateWindow,
        Self::Click,
        Self::TypeText,
        Self::PressKey,
        Self::Scroll,
        Self::SetValue,
        Self::PerformSecondaryAction,
        Self::SelectText,
        Self::Drag,
        Self::Paste,
        Self::DragPaths,
        Self::DebugTap,
        Self::SubscribeSystemState,
        Self::GetSystemState,
        Self::UnsubscribeSystemState,
    ];

    /// Return the numeric tag.
    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Return the tool name for this tag.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ListApps => "list_apps",
            Self::ListWindows => "list_windows",
            Self::GetWindow => "get_window",
            Self::LaunchApp => "launch_app",
            Self::GetAppState => "get_app_state",
            Self::GetWindowState => "get_window_state",
            Self::ActivateWindow => "activate_window",
            Self::Click => "click",
            Self::TypeText => "type_text",
            Self::PressKey => "press_key",
            Self::Scroll => "scroll",
            Self::SetValue => "set_value",
            Self::PerformSecondaryAction => "perform_secondary_action",
            Self::SelectText => "select_text",
            Self::Drag => "drag",
            Self::Paste => "paste",
            Self::DragPaths => "drag_paths",
            Self::DebugTap => "debug_tap",
            Self::SubscribeSystemState => "subscribe_system_state",
            Self::GetSystemState => "get_system_state",
            Self::UnsubscribeSystemState => "unsubscribe_system_state",
        }
    }

    /// Return the tag for a numeric value, or `None` when it is not 0..=20.
    #[must_use]
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.iter().copied().find(|tag| tag.index() == index)
    }
}

/// Report a tool name that is not one of the 21 public tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTool {
    name: String,
}

impl UnknownTool {
    /// Build the refusal for `name`.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }

    /// Return the rejected name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for UnknownTool {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown tool: {}", self.name)
    }
}

impl std::error::Error for UnknownTool {}

/// Resolve a tool name to its tag in tag order.
///
/// # Errors
///
/// Return [`UnknownTool`] whose display text is `unknown tool: <name>`.
pub fn resolve(name: &str) -> Result<ToolTag, UnknownTool> {
    ToolTag::ALL
        .iter()
        .copied()
        .find(|tag| tag.name() == name)
        .ok_or_else(|| UnknownTool::new(name))
}

/// Resolve a tool name to its tag when this build exposes the tool.
///
/// RD-19/D-22: a feature-off `debug_tap` name takes the unknown-tool path
/// and displays `unknown tool: debug_tap`.
///
/// # Errors
///
/// Return [`UnknownTool`] whose display text is `unknown tool: <name>` for a
/// name outside the 21 tools, and for `debug_tap` when the `debug-tap` feature
/// is off.
pub fn resolve_active(name: &str) -> Result<ToolTag, UnknownTool> {
    let tag = resolve(name)?;
    if tag == ToolTag::DebugTap && !super::debug_tap::available() {
        return Err(UnknownTool::new(name));
    }
    Ok(tag)
}

/// Dispatch a tool name to a handler by tag order.
///
/// # Errors
///
/// Return [`UnknownTool`] whose display text is `unknown tool: <name>`.
pub fn dispatch<F>(name: &str, mut handler: F) -> Result<ToolTag, UnknownTool>
where
    F: FnMut(ToolTag),
{
    let tag = resolve(name)?;
    handler(tag);
    Ok(tag)
}
