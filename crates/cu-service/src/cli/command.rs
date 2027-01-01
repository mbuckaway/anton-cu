// SPDX-License-Identifier: MIT

//! The `anton-cu` clap command tree and tool-argument mapping.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use cu_service::mcp::recording;
use serde::Serialize;
use serde_json::{Map, Value};

use super::RunError;

/// The default per-call deadline in milliseconds.
pub const DEFAULT_DEADLINE_MS: i64 = 180_000;

/// Parse one JSON flag value.
fn parse_json_value(raw: &str) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|error| format!("invalid JSON: {error}"))
}

/// The common global flags shared by every subcommand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Common {
    /// The per-call deadline in milliseconds.
    pub deadline_ms: i64,
    /// The directory that receives returned image attachments.
    pub attachment_dir: Option<PathBuf>,
    /// Whether to print compact JSON output.
    pub json: bool,
}

impl Common {
    /// Merge per-line session flags over the session defaults.
    #[must_use]
    pub fn merged_with(&self, line: &Self) -> Self {
        Self {
            deadline_ms: if line.deadline_ms == DEFAULT_DEADLINE_MS {
                self.deadline_ms
            } else {
                line.deadline_ms
            },
            attachment_dir: line
                .attachment_dir
                .clone()
                .or_else(|| self.attachment_dir.clone()),
            json: self.json || line.json,
        }
    }
}

/// The top-level `anton-cu` parser.
#[derive(Debug, Parser, PartialEq)]
#[command(
    name = "anton-cu",
    version,
    about = "Anton-CU runtime service, MCP front-end and tool client",
    color = clap::ColorChoice::Never
)]
pub struct Cli {
    /// Maximum time to wait for one tool call, in milliseconds.
    #[arg(
        long = "deadline-ms",
        global = true,
        value_name = "MS",
        default_value_t = DEFAULT_DEADLINE_MS
    )]
    pub deadline_ms: i64,
    /// Directory that receives returned image attachments.
    #[arg(long = "attachment-dir", global = true, value_name = "DIR")]
    pub attachment_dir: Option<PathBuf>,
    /// Print one-line JSON output.
    #[arg(long = "json", global = true)]
    pub json: bool,
    /// The selected subcommand.
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// Return the common flags of this invocation.
    #[must_use]
    pub fn common(&self) -> Common {
        Common {
            deadline_ms: self.deadline_ms,
            attachment_dir: self.attachment_dir.clone(),
            json: self.json,
        }
    }
}

/// One tool invocation built from a command's flags.
#[derive(Debug, Clone, PartialEq)]
pub struct Invocation {
    /// The frozen tool method name.
    pub method: &'static str,
    /// The decoded arguments object.
    pub arguments: Map<String, Value>,
}

/// The subcommand tree of `anton-cu`.
#[derive(Debug, Subcommand, PartialEq)]
pub enum Command {
    /// Run the per-user service.
    Service,
    /// Serve the MCP stdio front-end.
    Mcp,
    /// Run the prepared-update helper.
    Update,
    /// Execute tool subcommands from stdin over one persistent UDS connection.
    Session,
    /// List applications.
    #[command(name = "list-apps")]
    ListApps(ListAppsArgs),
    /// List windows.
    #[command(name = "list-windows")]
    ListWindows(ListWindowsArgs),
    /// Get one window.
    #[command(name = "get-window")]
    GetWindow(GetWindowArgs),
    /// Launch an application.
    #[command(name = "launch-app")]
    LaunchApp(LaunchAppArgs),
    /// Observe application state.
    #[command(name = "get-app-state")]
    GetAppState(GetAppStateArgs),
    /// Observe window state.
    #[command(name = "get-window-state")]
    GetWindowState(GetWindowStateArgs),
    /// Activate a window.
    #[command(name = "activate-window")]
    ActivateWindow(ActivateWindowArgs),
    /// Click a screenshot point or accessibility node.
    #[command(name = "click")]
    Click(ClickArgs),
    /// Type text.
    #[command(name = "type-text")]
    TypeText(TypeTextArgs),
    /// Press a key or a key batch.
    #[command(name = "press-key")]
    PressKey(PressKeyArgs),
    /// Scroll.
    #[command(name = "scroll")]
    Scroll(ScrollArgs),
    /// Set an element value.
    #[command(name = "set-value")]
    SetValue(SetValueArgs),
    /// Perform a secondary accessibility action.
    #[command(name = "perform-secondary-action")]
    PerformSecondaryAction(PerformSecondaryActionArgs),
    /// Select text in an element.
    #[command(name = "select-text")]
    SelectText(SelectTextArgs),
    /// Drag between two points.
    #[command(name = "drag")]
    Drag(DragArgs),
    /// Paste text.
    #[command(name = "paste")]
    Paste(PasteArgs),
    /// Drag along one or more paths.
    #[command(name = "drag-paths")]
    DragPaths(DragPathsArgs),
    /// Tap debug events.
    #[cfg(feature = "debug-tap")]
    #[command(name = "debug-tap")]
    DebugTap(DebugTapArgs),
    /// Subscribe to system state.
    #[command(name = "subscribe-system-state")]
    SubscribeSystemState(SubscribeSystemStateArgs),
    /// Get system state.
    #[command(name = "get-system-state")]
    GetSystemState(GetSystemStateArgs),
    /// Unsubscribe from system state.
    #[command(name = "unsubscribe-system-state")]
    UnsubscribeSystemState(UnsubscribeSystemStateArgs),
    /// Start a recording session.
    #[command(name = "event-stream-start")]
    EventStreamStart(ConsentArgs),
    /// Report recording status.
    #[command(name = "event-stream-status")]
    EventStreamStatus,
    /// Stop the recording session.
    #[command(name = "event-stream-stop")]
    EventStreamStop,
    /// Start a task-scoped recording session.
    #[command(name = "event-stream-start-task")]
    EventStreamStartTask(ConsentArgs),
}

impl Command {
    /// Return the frozen tool name for a tool or recording subcommand.
    #[must_use]
    pub fn tool_name(&self) -> Option<&'static str> {
        match self {
            Self::ListApps(_) => Some("list_apps"),
            Self::ListWindows(_) => Some("list_windows"),
            Self::GetWindow(_) => Some("get_window"),
            Self::LaunchApp(_) => Some("launch_app"),
            Self::GetAppState(_) => Some("get_app_state"),
            Self::GetWindowState(_) => Some("get_window_state"),
            Self::ActivateWindow(_) => Some("activate_window"),
            Self::Click(_) => Some("click"),
            Self::TypeText(_) => Some("type_text"),
            Self::PressKey(_) => Some("press_key"),
            Self::Scroll(_) => Some("scroll"),
            Self::SetValue(_) => Some("set_value"),
            Self::PerformSecondaryAction(_) => Some("perform_secondary_action"),
            Self::SelectText(_) => Some("select_text"),
            Self::Drag(_) => Some("drag"),
            Self::Paste(_) => Some("paste"),
            Self::DragPaths(_) => Some("drag_paths"),
            #[cfg(feature = "debug-tap")]
            Self::DebugTap(_) => Some("debug_tap"),
            Self::SubscribeSystemState(_) => Some("subscribe_system_state"),
            Self::GetSystemState(_) => Some("get_system_state"),
            Self::UnsubscribeSystemState(_) => Some("unsubscribe_system_state"),
            Self::EventStreamStart(_) => Some(recording::TOOL_EVENT_STREAM_START),
            Self::EventStreamStatus => Some(recording::TOOL_EVENT_STREAM_STATUS),
            Self::EventStreamStop => Some(recording::TOOL_EVENT_STREAM_STOP),
            Self::EventStreamStartTask(_) => Some(recording::TOOL_EVENT_STREAM_START_TASK),
            Self::Service | Self::Mcp | Self::Update | Self::Session => None,
        }
    }

    /// Return whether this command is one of the four recording tools.
    #[must_use]
    pub fn is_recording(&self) -> bool {
        self.tool_name()
            .is_some_and(|name| recording::recording_tool_names().contains(&name))
    }

    /// Return whether the command carried the explicit `--consent` flag.
    #[must_use]
    pub fn consent_requested(&self) -> bool {
        match self {
            Self::EventStreamStart(args) | Self::EventStreamStartTask(args) => args.consent,
            _ => false,
        }
    }

    /// Build the invocation for an invoke-tool subcommand, or `None` for a
    /// verb, session or recording subcommand.
    ///
    /// # Errors
    ///
    /// Return [`RunError::ArgumentsEncode`] when the arguments do not encode.
    pub fn invocation(&self) -> Result<Option<Invocation>, RunError> {
        let (method, arguments) = match self {
            Self::ListApps(args) => ("list_apps", to_arguments(args)?),
            Self::ListWindows(args) => ("list_windows", to_arguments(args)?),
            Self::GetWindow(args) => ("get_window", to_arguments(args)?),
            Self::LaunchApp(args) => ("launch_app", to_arguments(args)?),
            Self::GetAppState(args) => ("get_app_state", to_arguments(args)?),
            Self::GetWindowState(args) => ("get_window_state", to_arguments(args)?),
            Self::ActivateWindow(args) => ("activate_window", to_arguments(args)?),
            Self::Click(args) => ("click", to_arguments(args)?),
            Self::TypeText(args) => ("type_text", to_arguments(args)?),
            Self::PressKey(args) => ("press_key", to_arguments(args)?),
            Self::Scroll(args) => ("scroll", to_arguments(args)?),
            Self::SetValue(args) => ("set_value", to_arguments(args)?),
            Self::PerformSecondaryAction(args) => ("perform_secondary_action", to_arguments(args)?),
            Self::SelectText(args) => ("select_text", to_arguments(args)?),
            Self::Drag(args) => ("drag", to_arguments(args)?),
            Self::Paste(args) => ("paste", to_arguments(args)?),
            Self::DragPaths(args) => ("drag_paths", to_arguments(args)?),
            #[cfg(feature = "debug-tap")]
            Self::DebugTap(args) => ("debug_tap", to_arguments(args)?),
            Self::SubscribeSystemState(args) => ("subscribe_system_state", to_arguments(args)?),
            Self::GetSystemState(args) => ("get_system_state", to_arguments(args)?),
            Self::UnsubscribeSystemState(args) => ("unsubscribe_system_state", to_arguments(args)?),
            Self::Service | Self::Mcp | Self::Update | Self::Session => return Ok(None),
            Self::EventStreamStart(_)
            | Self::EventStreamStatus
            | Self::EventStreamStop
            | Self::EventStreamStartTask(_) => return Ok(None),
        };
        Ok(Some(Invocation { method, arguments }))
    }
}

/// Encode a tool argument struct into the JSON object with nulls removed.
///
/// # Errors
///
/// Return [`RunError::ArgumentsEncode`] when `value` cannot be serialized.
pub(crate) fn to_arguments<T: Serialize>(value: &T) -> Result<Map<String, Value>, RunError> {
    let serialized = serde_json::to_value(value).map_err(|_| RunError::ArgumentsEncode)?;
    let Value::Object(map) = serialized else {
        return Ok(Map::new());
    };
    Ok(map
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .collect())
}

/// The shared `--consent` flag of the recording start subcommands.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct ConsentArgs {
    /// Grant recording consent without an interactive prompt.
    #[arg(long = "consent")]
    pub consent: bool,
}

/// Arguments of `list-apps`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct ListAppsArgs {
    /// List only running targetable apps.
    #[arg(long = "running-only", num_args = 0..=1, default_missing_value = "true")]
    pub running_only: Option<bool>,
    /// Include read-only usage metadata.
    #[arg(long = "include-usage", num_args = 0..=1, default_missing_value = "true")]
    pub include_usage: Option<bool>,
    /// Sort by usage descending, then last-used date.
    #[arg(long = "sort-by-usage", num_args = 0..=1, default_missing_value = "true")]
    pub sort_by_usage: Option<bool>,
}

/// Arguments of `list-windows`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct ListWindowsArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
}

/// Arguments of `get-window`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct GetWindowArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The required window id.
    #[arg(long = "window-id")]
    pub window_id: u32,
}

/// Arguments of `launch-app`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct LaunchAppArgs {
    /// The app name or bundle id to launch.
    #[arg(long = "app")]
    pub app: String,
    /// Wait for the primary window without activating.
    #[arg(
        long = "wait-for-window",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub wait_for_window: Option<bool>,
    /// Primary-window wait budget in milliseconds.
    #[arg(long = "timeout-ms")]
    pub timeout_ms: Option<i64>,
}

/// Arguments of `get-app-state`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct GetAppStateArgs {
    /// Extra window ids to inspect.
    #[arg(long = "additional-window-ids", value_delimiter = ',')]
    pub additional_window_ids: Option<Vec<u32>>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// A case-insensitive filter on rendered AX lines.
    #[arg(long = "ax-filter")]
    pub ax_filter: Option<String>,
    /// Return the full tree instead of a diff.
    #[arg(long = "disable-diff", num_args = 0..=1, default_missing_value = "true")]
    pub disable_diff: Option<bool>,
    /// The observation mode: full, image or ax.
    #[arg(long = "mode")]
    pub mode: Option<String>,
    /// The node delivery mode: full or incremental.
    #[arg(long = "node-delivery")]
    pub node_delivery: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// A window-local capture sub-region as JSON.
    #[arg(long = "rect-json", value_parser = parse_json_value)]
    pub rect: Option<Value>,
    /// The screenshot detail level: standard or high.
    #[arg(long = "screenshot-detail")]
    pub screenshot_detail: Option<String>,
    /// The zero-based raw node offset.
    #[arg(long = "offset")]
    pub offset: Option<i64>,
    /// Raw nodes per page.
    #[arg(long = "limit")]
    pub limit: Option<i64>,
    /// The saved-page snapshot id.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// The AX view: compact or interactive.
    #[arg(long = "view")]
    pub view: Option<String>,
    /// Inspect this window instead of the primary window.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `get-window-state`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct GetWindowStateArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// Request a screenshot.
    #[arg(
        long = "include-screenshot",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub include_screenshot: Option<bool>,
    /// Request AX text.
    #[arg(
        long = "include-text",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub include_text: Option<bool>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// A window-local capture sub-region as JSON.
    #[arg(long = "rect-json", value_parser = parse_json_value)]
    pub rect: Option<Value>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
    /// The screenshot detail level: standard or high.
    #[arg(long = "screenshot-detail")]
    pub screenshot_detail: Option<String>,
}

/// Arguments of `activate-window`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct ActivateWindowArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `click`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct ClickArgs {
    /// Allow one foreground retry when policy permits it.
    #[arg(
        long = "allow-foreground-fallback",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub allow_foreground_fallback: Option<bool>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The mouse button: left, right or middle.
    #[arg(long = "button")]
    pub button: Option<String>,
    /// The explicit mouse channel: auto, skylight or public.
    #[arg(long = "channel")]
    pub channel: Option<String>,
    /// The click count, 1 to 3.
    #[arg(long = "count")]
    pub count: Option<u32>,
    /// The press duration in milliseconds.
    #[arg(long = "hold-ms")]
    pub hold_ms: Option<i64>,
    /// The pre-down hover dwell in milliseconds.
    #[arg(long = "hover-ms")]
    pub hover_ms: Option<i64>,
    /// The node index from `get-app-state`.
    #[arg(long = "index")]
    pub index: Option<i64>,
    /// The canonical mouse button: left, right or middle.
    #[arg(long = "mouse-button")]
    pub mouse_button: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id for coordinate clicks.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for indexed clicks.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// Opt in to AX postcondition verification.
    #[arg(long = "verify-after", num_args = 0..=1, default_missing_value = "true")]
    pub verify_after: Option<bool>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    #[arg(long = "x")]
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    #[arg(long = "y")]
    pub y: Option<f64>,
}

/// Arguments of `type-text`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct TypeTextArgs {
    /// Force the foreground input path.
    #[arg(long = "activate", num_args = 0..=1, default_missing_value = "true")]
    pub activate: Option<bool>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// Select all and delete before typing.
    #[arg(long = "clear", num_args = 0..=1, default_missing_value = "true")]
    pub clear: Option<bool>,
    /// The snapshot index to click-focus before typing.
    #[arg(long = "index")]
    pub index: Option<i64>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// Press Return after typing.
    #[arg(long = "submit", num_args = 0..=1, default_missing_value = "true")]
    pub submit: Option<bool>,
    /// The text to type.
    #[arg(long = "text")]
    pub text: String,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    #[arg(long = "x")]
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    #[arg(long = "y")]
    pub y: Option<f64>,
}

/// Arguments of `press-key`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct PressKeyArgs {
    /// Use the raise fallback path.
    #[arg(long = "activate", num_args = 0..=1, default_missing_value = "true")]
    pub activate: Option<bool>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The key or whitespace-separated key batch.
    #[arg(long = "keys")]
    pub keys: String,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `scroll`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct ScrollArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// Legacy horizontal delta; positive scrolls right.
    #[arg(long = "dx")]
    pub dx: Option<i64>,
    /// Legacy vertical delta; positive scrolls up.
    #[arg(long = "dy")]
    pub dy: Option<i64>,
    /// The node index from `get-app-state`.
    #[arg(long = "index")]
    pub index: Option<i64>,
    /// Page count; positive scrolls up, negative down.
    #[arg(long = "page")]
    pub page: Option<i64>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    #[arg(long = "x")]
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    #[arg(long = "y")]
    pub y: Option<f64>,
}

/// Arguments of `set-value`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct SetValueArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// Submit an `AXSearchField` after a verified write.
    #[arg(long = "autosubmit", num_args = 0..=1, default_missing_value = "true")]
    pub autosubmit: Option<bool>,
    /// The node index.
    #[arg(long = "index")]
    pub index: i64,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// The value to set.
    #[arg(long = "value")]
    pub value: String,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `perform-secondary-action`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct PerformSecondaryActionArgs {
    /// The action name; default `AXShowMenu`.
    #[arg(long = "action")]
    pub action: Option<String>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The node index.
    #[arg(long = "index")]
    pub index: i64,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `select-text`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct SelectTextArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The node index.
    #[arg(long = "index")]
    pub index: i64,
    /// The selection length.
    #[arg(long = "length")]
    pub length: Option<i64>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The text before the match used to disambiguate.
    #[arg(long = "prefix")]
    pub prefix: Option<String>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The selection style: text, cursor_before or cursor_after.
    #[arg(long = "selection")]
    pub selection: Option<String>,
    /// The AX snapshot id for the index.
    #[arg(long = "snapshot-id")]
    pub snapshot_id: Option<String>,
    /// The selection start offset.
    #[arg(long = "start")]
    pub start: Option<i64>,
    /// The text after the match used to disambiguate.
    #[arg(long = "suffix")]
    pub suffix: Option<String>,
    /// The text to select.
    #[arg(long = "text")]
    pub text: Option<String>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `drag`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct DragArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The start x coordinate.
    #[arg(long = "from-x")]
    pub from_x: f64,
    /// The start y coordinate.
    #[arg(long = "from-y")]
    pub from_y: f64,
    /// The press-and-hold duration in milliseconds.
    #[arg(long = "hold-ms")]
    pub hold_ms: Option<i64>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The gap between interpolated moves in milliseconds.
    #[arg(long = "step-ms")]
    pub step_ms: Option<i64>,
    /// The number of interpolated steps.
    #[arg(long = "steps")]
    pub steps: Option<i64>,
    /// The end x coordinate.
    #[arg(long = "to-x")]
    pub to_x: f64,
    /// The end y coordinate.
    #[arg(long = "to-y")]
    pub to_y: f64,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `paste`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct PasteArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The clipboard format: text, md or html.
    #[arg(long = "format")]
    pub format: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The text to paste.
    #[arg(long = "text")]
    pub text: String,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `drag-paths`.
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct DragPathsArgs {
    /// Abort the batch on real-cursor intrusion.
    #[arg(
        long = "abort-if-cursor-in-window",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub abort_if_cursor_in_window: Option<bool>,
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The drag paths as a JSON array.
    #[arg(long = "paths-json", value_parser = parse_json_value)]
    pub paths: Value,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The screenshot id for all paths.
    #[arg(long = "screenshot-id")]
    pub screenshot_id: Option<String>,
    /// The window id.
    #[arg(long = "window-id")]
    pub window_id: Option<u32>,
}

/// Arguments of `debug-tap`.
#[cfg(feature = "debug-tap")]
#[derive(Debug, Clone, Args, PartialEq, Serialize)]
pub struct DebugTapArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
    /// The tap duration in seconds.
    #[arg(long = "seconds")]
    pub seconds: Option<f64>,
}

/// Arguments of `subscribe-system-state`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct SubscribeSystemStateArgs {
    /// The app name or bundle id filter.
    #[arg(long = "app")]
    pub app: Option<String>,
    /// The process id filter.
    #[arg(long = "pid")]
    pub pid: Option<i32>,
}

/// Arguments of `get-system-state`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct GetSystemStateArgs {
    /// The subscription id.
    #[arg(long = "subscription-id")]
    pub subscription_id: String,
}

/// Arguments of `unsubscribe-system-state`.
#[derive(Debug, Clone, Args, PartialEq, Eq, Serialize)]
pub struct UnsubscribeSystemStateArgs {
    /// The subscription id.
    #[arg(long = "subscription-id")]
    pub subscription_id: String,
}
