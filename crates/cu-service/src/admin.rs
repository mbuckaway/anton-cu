// SPDX-License-Identifier: LicenseRef-Proprietary

//! Memory-only preview frame store, the frozen admin op table and `status.get`
//! (RE3 RT34, RE5 RT53).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use cu_core::access::{
    self, DESKTOP_ACCESS_FILE, DESKTOP_ACCESS_VERSION, DesktopAccessFile, SETTINGS_FILE,
    SettingsFile,
};
use cu_core::agentconfig::{
    AdapterError, AgentDetection, AgentId, ApplyResult, DetectionReport, Outcome, Ownership,
};
use cu_core::attachment::encode_base64;
use cu_core::error::RecordingError;
use cu_core::platform::Permissions;
use cu_core::record::ConsentDecision;
use cu_core::uds::dispatch::ProtocolError;
use cu_core::update::UpdateError;
use cu_macos::permissions::{
    EnsureOutcome, EnsureRequest, FullDiskAccessError, FullDiskAccessState, GuideKind,
    PermissionRuntime,
};
use cu_macos::safari_automation::{ProbeState, ProbeTiming};
use cu_macos::webdriver::{self, WebdriverContext, WriteOutcome, WriteState};
use serde_json::{Map, Value, json};

use crate::recording::{RecordingCoordinator, StatusReply};
use crate::update::{CheckOutcome, PrepareRequest, UpdateService};
use crate::watchdog::WatchdogStatus;

/// The Safari Developer-features pane label named in the status line.
pub const SAFARI_PANE_WEB_DEVELOPER: &str =
    "Settings ▸ Advanced ▸ Show features for web developers";

/// The Safari remote-automation pane label named in the status line.
pub const SAFARI_PANE_REMOTE_AUTOMATION: &str = "Settings ▸ Developer ▸ Allow remote automation";

/// The error text for a non-boolean `args.enabled`.
pub const ERROR_ARGS_ENABLED: &str = "args.enabled must be a boolean";

/// The error text for a malformed `args.agents` filter.
pub const ERROR_ARGS_AGENTS: &str = "args.agents must be an array of agent ids";

/// The error text for a non-boolean `args.refresh_agents`.
pub const ERROR_ARGS_REFRESH_AGENTS: &str = "args.refresh_agents must be a boolean";

/// The error text for a non-boolean `args.refresh`.
pub const ERROR_ARGS_REFRESH: &str = "args.refresh must be a boolean";

/// The error text for a missing or non-boolean `args.needs_ax`.
pub const ERROR_ARGS_NEEDS_AX: &str = "args.needs_ax must be a boolean";

/// The error text for a missing or non-boolean `args.needs_screen`.
pub const ERROR_ARGS_NEEDS_SCREEN: &str = "args.needs_screen must be a boolean";

/// The error text for a non-boolean `args.needs_fda`.
pub const ERROR_ARGS_NEEDS_FDA: &str = "args.needs_fda must be a boolean";

/// The error text for a non-positive or non-integer `args.timeout_ms`.
pub const ERROR_ARGS_TIMEOUT_MS: &str = "args.timeout_ms must be a positive integer";

/// The error text for a missing or unknown `args.kind` on `permissions.guide`.
pub const ERROR_ARGS_GUIDE_KIND: &str = "args.kind must be \"accessibility\"";

/// The error text for a missing or non-string `args.version` on `update.prepare`.
pub const ERROR_ARGS_UPDATE_VERSION: &str = "args.version must be a non-empty string";

/// The error text for a missing or non-string `args.asset_url` on `update.prepare`.
pub const ERROR_ARGS_UPDATE_ASSET_URL: &str = "args.asset_url must be a non-empty string";

/// The error text for a missing or non-string `args.sha256` on `update.prepare`.
pub const ERROR_ARGS_UPDATE_SHA256: &str = "args.sha256 must be a non-empty string";

/// The error text for a missing or non-string `args.signature_url` on `update.prepare`.
pub const ERROR_ARGS_UPDATE_SIGNATURE_URL: &str = "args.signature_url must be a non-empty string";

/// The advisory Input Monitoring wire value (`OPEN-6`).
pub const INPUT_MONITORING_NOT_REQUIRED: &str = "not_required";

/// The error code when a peer calls a Safari op without the seam wired.
pub const REASON_SAFARI_UNAVAILABLE: &str = "safari_unavailable";

/// The error code for a missing Full Disk Access grant.
pub const ERROR_WEBDRIVER_PLIST_DENIED: &str = "webdriver_plist_denied";

/// The error code when a successful write needs a Safari restart.
pub const ERROR_SAFARI_RESTART_REQUIRED: &str = "safari_restart_required";

/// The dialog title shown when Safari must restart.
pub const RESTART_DIALOG_TITLE: &str = "Restart Safari to finish enabling Safari automation";

/// The three dialog buttons in order.
pub const RESTART_DIALOG_BUTTONS: [&str; 3] = ["Later", "Check Again", "Open Safari"];

/// The Full Disk Access pane URL returned with the denial record.
pub const FULL_DISK_ACCESS_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";

/// The TCC service name for Full Disk Access.
pub const TCC_SERVICE_ALL_FILES: &str = "SystemPolicyAllFiles";

/// The thread-safe per-host detection cache.
pub(crate) struct DetectionCache {
    entries: Mutex<HashMap<PathBuf, DetectionReport>>,
}

impl DetectionCache {
    /// Create an empty cache.
    pub(crate) fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<PathBuf, DetectionReport>> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Return the cached report for `key`, computing and storing it on a miss.
    pub(crate) fn detect(
        &self,
        key: &Path,
        compute: impl FnOnce() -> DetectionReport,
    ) -> DetectionReport {
        let mut entries = self.lock();
        if let Some(report) = entries.get(key) {
            return report.clone();
        }
        let report = compute();
        entries.insert(key.to_path_buf(), report.clone());
        report
    }

    /// Recompute the report for `key` and replace the cached entry.
    pub(crate) fn refresh(
        &self,
        key: &Path,
        compute: impl FnOnce() -> DetectionReport,
    ) -> DetectionReport {
        let mut entries = self.lock();
        let report = compute();
        entries.insert(key.to_path_buf(), report.clone());
        report
    }

    /// Remove the cached entry for `key`.
    pub(crate) fn invalidate(&self, key: &Path) {
        let mut entries = self.lock();
        entries.remove(key);
    }
}

fn detection_cache() -> &'static DetectionCache {
    static CACHE: OnceLock<DetectionCache> = OnceLock::new();
    CACHE.get_or_init(DetectionCache::new)
}

/// The Safari admin I/O boundary; unit tests replace it with a mock.
#[cfg_attr(test, mockall::automock)]
pub trait SafariAdmin {
    /// Return the cached detection report for the host, computing it on a miss.
    fn detect(&self) -> DetectionReport;

    /// Recompute and store a fresh detection report for the host.
    fn refresh_detection(&self) -> DetectionReport;

    /// Apply the enable or disable operation to one detected agent.
    ///
    /// # Errors
    ///
    /// Return the typed adapter refusal.
    fn apply_agent(&self, agent: AgentId, enabled: bool) -> Result<ApplyResult, AdapterError>;

    /// Run the user-initiated WebDriver probe.
    fn probe(&self) -> ProbeState;

    /// Write or remove the Safari automation plist value.
    fn write_webdriver(&self, enabled: bool) -> WriteOutcome;
}

/// The real macOS Safari admin implementation.
pub struct SystemSafariAdmin {
    host: cu_macos::agentconfig::AgentHost,
    home: PathBuf,
    state_root: PathBuf,
    timestamp: u64,
}

impl SystemSafariAdmin {
    /// Build the admin for an explicit home directory.
    #[must_use]
    pub fn for_home(home: &std::path::Path) -> Self {
        Self::for_home_with(home, cu_core::config::env_value)
    }

    /// Build the admin for a home directory with an injected environment lookup.
    fn for_home_with(home: &std::path::Path, lookup: impl Fn(&str) -> Option<String>) -> Self {
        let host = cu_macos::agentconfig::AgentHost::with_lookup(home, lookup);
        let state_root = host.state_root().to_path_buf();
        Self {
            host,
            home: home.to_path_buf(),
            state_root,
            timestamp: current_timestamp(),
        }
    }

    /// Build the admin from explicit values for hermetic unit tests.
    #[cfg(test)]
    #[must_use]
    pub fn synthetic(
        host: cu_macos::agentconfig::AgentHost,
        home: std::path::PathBuf,
        state_root: std::path::PathBuf,
        timestamp: u64,
    ) -> Self {
        Self {
            host,
            home,
            state_root,
            timestamp,
        }
    }
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

impl SafariAdmin for SystemSafariAdmin {
    fn detect(&self) -> DetectionReport {
        detection_cache().detect(&self.home, || {
            cu_macos::agentconfig::detect_and_resolve(&self.host)
        })
    }

    fn refresh_detection(&self) -> DetectionReport {
        detection_cache().refresh(&self.home, || {
            cu_macos::agentconfig::detect_and_resolve(&self.host)
        })
    }

    fn apply_agent(&self, agent: AgentId, enabled: bool) -> Result<ApplyResult, AdapterError> {
        let result = cu_macos::agentconfig::apply_agent(agent, &self.host, enabled, self.timestamp);
        detection_cache().invalidate(&self.home);
        result
    }

    fn probe(&self) -> ProbeState {
        cu_macos::safari_automation::probe_system(&self.home, &ProbeTiming::default())
    }

    fn write_webdriver(&self, enabled: bool) -> WriteOutcome {
        let context = WebdriverContext::system(
            &self.home,
            &self.state_root,
            self.timestamp,
            webdriver::safari_running(),
        );
        webdriver::write_and_restart_state(&context, enabled)
    }
}

/// The only admin tier type supported in RE3 (`type:"admin"`).
pub const ADMIN_TYPE: &str = "admin";

/// The admin envelope version supported by this runtime (`DESIGN.md` §6.4).
pub const ADMIN_VERSION: u64 = 1;

/// The preview operation name.
pub const PREVIEW_GET: &str = "preview.get";

/// The 11 frozen admin ops routed by RE5 (`DESIGN.md` §6.4, `ARCHITECTURE.md` §4.2).
pub const ADMIN_OPS: &[&str] = &[
    "status.get",
    "permissions.ensure",
    "permissions.guide",
    "desktop_access.set",
    "preview.get",
    "recording.start",
    "recording.stop",
    "recording.discard",
    "recording.status",
    "update.check",
    "update.prepare",
];

/// The frozen ops outside [`ADMIN_OPS`]: `settings.*` (landed in RE9 RT126) and
/// `mcp.safari.*` (owned by RE6).
pub const LATER_ADMIN_OPS: &[&str] = &[
    "settings.get",
    "settings.set",
    "mcp.safari.get",
    "mcp.safari.set",
    "mcp.safari.check",
    "mcp.safari.enable",
];

/// The full 17-op frozen admin set (`DESIGN.md` §6.4).
pub const FROZEN_ADMIN_OPS: &[&str] = &[
    "status.get",
    "settings.get",
    "settings.set",
    "permissions.ensure",
    "permissions.guide",
    "desktop_access.set",
    "preview.get",
    "mcp.safari.get",
    "mcp.safari.set",
    "mcp.safari.check",
    "mcp.safari.enable",
    "recording.start",
    "recording.stop",
    "recording.discard",
    "recording.status",
    "update.check",
    "update.prepare",
];

/// The error text for an op outside the frozen 17-op set.
pub const ERROR_UNSUPPORTED_OP: &str = "unsupported admin op";

/// The error text for a non-string `args.session_id` (`DESIGN.md` §6.4).
pub const ERROR_ARGS_SESSION_ID: &str = "args.session_id must be a string";

/// The error text for a missing `args.session_id` on a recording op.
pub const ERROR_ARGS_SESSION_ID_REQUIRED: &str = "args.session_id is required";

/// The error text for a non-boolean `args.task_only`.
pub const ERROR_ARGS_TASK_ONLY: &str = "args.task_only must be a boolean";

/// The error text for a `recording.discard` without `confirm: true`.
pub const ERROR_ARGS_CONFIRM: &str = "args.confirm must be true";

/// The error text for a non-boolean `args.launch_at_login`.
pub const ERROR_ARGS_LAUNCH_AT_LOGIN: &str = "args.launch_at_login must be a boolean";

/// The error text for a `args.menu_bar_icon` outside the allow-list.
pub const ERROR_ARGS_MENU_BAR_ICON: &str = "args.menu_bar_icon must be one of a-mark, shield, grid";

/// The error text for admin args that are present but not an object.
pub const ERROR_ARGS_OBJECT: &str = "args must be an object";

/// The error text for a `settings.set` without a recognized field.
pub const ERROR_ARGS_SETTINGS_EMPTY: &str =
    "args must include at least one of launch_at_login or menu_bar_icon";

/// The wire reason for a frozen op whose handler has not landed.
pub const REASON_NOT_IMPLEMENTED: &str = "not_implemented";

/// One frozen admin op (`DESIGN.md` §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminOp {
    /// `status.get`.
    StatusGet,
    /// `permissions.ensure`.
    PermissionsEnsure,
    /// `permissions.guide`.
    PermissionsGuide,
    /// `desktop_access.set`.
    DesktopAccessSet,
    /// `preview.get`.
    PreviewGet,
    /// `recording.start`.
    RecordingStart,
    /// `recording.stop`.
    RecordingStop,
    /// `recording.discard`.
    RecordingDiscard,
    /// `recording.status`.
    RecordingStatus,
    /// `update.check`.
    UpdateCheck,
    /// `update.prepare`.
    UpdatePrepare,
    /// `settings.get` (landed in RE9 RT126).
    SettingsGet,
    /// `settings.set` (landed in RE9 RT126).
    SettingsSet,
    /// `mcp.safari.get` (owned by RE6).
    McpSafariGet,
    /// `mcp.safari.set` (owned by RE6).
    McpSafariSet,
    /// `mcp.safari.check` (owned by RE6).
    McpSafariCheck,
    /// `mcp.safari.enable` (owned by RE6).
    McpSafariEnable,
}

impl AdminOp {
    /// Return the wire op name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StatusGet => "status.get",
            Self::PermissionsEnsure => "permissions.ensure",
            Self::PermissionsGuide => "permissions.guide",
            Self::DesktopAccessSet => "desktop_access.set",
            Self::PreviewGet => "preview.get",
            Self::RecordingStart => "recording.start",
            Self::RecordingStop => "recording.stop",
            Self::RecordingDiscard => "recording.discard",
            Self::RecordingStatus => "recording.status",
            Self::UpdateCheck => "update.check",
            Self::UpdatePrepare => "update.prepare",
            Self::SettingsGet => "settings.get",
            Self::SettingsSet => "settings.set",
            Self::McpSafariGet => "mcp.safari.get",
            Self::McpSafariSet => "mcp.safari.set",
            Self::McpSafariCheck => "mcp.safari.check",
            Self::McpSafariEnable => "mcp.safari.enable",
        }
    }

    /// Parse one frozen admin op name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "status.get" => Some(Self::StatusGet),
            "permissions.ensure" => Some(Self::PermissionsEnsure),
            "permissions.guide" => Some(Self::PermissionsGuide),
            "desktop_access.set" => Some(Self::DesktopAccessSet),
            "preview.get" => Some(Self::PreviewGet),
            "recording.start" => Some(Self::RecordingStart),
            "recording.stop" => Some(Self::RecordingStop),
            "recording.discard" => Some(Self::RecordingDiscard),
            "recording.status" => Some(Self::RecordingStatus),
            "update.check" => Some(Self::UpdateCheck),
            "update.prepare" => Some(Self::UpdatePrepare),
            "settings.get" => Some(Self::SettingsGet),
            "settings.set" => Some(Self::SettingsSet),
            "mcp.safari.get" => Some(Self::McpSafariGet),
            "mcp.safari.set" => Some(Self::McpSafariSet),
            "mcp.safari.check" => Some(Self::McpSafariCheck),
            "mcp.safari.enable" => Some(Self::McpSafariEnable),
            _ => None,
        }
    }
}

/// The runtime status reported by `status.get`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeStatus {
    /// The UDS listener is serving connections.
    Listening,
    /// The watchdog is stopped.
    Stopped,
    /// The listener is unhealthy and a rebind is scheduled.
    Rebinding,
    /// No watchdog provider is wired.
    Disabled,
}

impl RuntimeStatus {
    /// Map an optional watchdog status to the handler status vocabulary.
    #[must_use]
    pub const fn from_watchdog(status: Option<WatchdogStatus>) -> Self {
        match status {
            Some(WatchdogStatus::Listening) => Self::Listening,
            Some(WatchdogStatus::Stopped) => Self::Stopped,
            Some(WatchdogStatus::Rebinding) => Self::Rebinding,
            None => Self::Disabled,
        }
    }

    /// Return the wire status string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Listening => "listening",
            Self::Stopped => "stopped",
            Self::Rebinding => "rebinding",
            Self::Disabled => "disabled",
        }
    }
}

/// The honest typed state of a subsystem in `status.get`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsystemState {
    /// The subsystem seam is wired and its values are present.
    Available,
    /// The owning subsystem has not landed, so the value is unknown.
    Unknown,
    /// No live recording session exists.
    Idle,
    /// The frozen op or seam has not landed in this runtime.
    Unavailable,
}

impl SubsystemState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Unknown => "unknown",
            Self::Idle => "idle",
            Self::Unavailable => "unavailable",
        }
    }
}

/// The runtime facts that admin op handling reads.
pub struct AdminContext<'a> {
    /// The runtime version that the handshake reports.
    pub runtime_version: &'a str,
    /// The permission probe seam, when wired.
    pub permissions: Option<&'a dyn Permissions>,
    /// The TCC permission runtime, when wired.
    pub permission_runtime: Option<&'a PermissionRuntime>,
    /// The shared memory-only preview frame store.
    pub preview: &'a PreviewStore,
    /// The live watchdog status, or `None` when no watchdog is wired.
    pub watchdog_status: Option<WatchdogStatus>,
    /// The Safari admin I/O seam, when wired.
    pub safari: Option<&'a dyn SafariAdmin>,
    /// The state root that holds the desktop-access file, when wired.
    pub state_root: Option<&'a Path>,
    /// The shared recording coordinator, when the server wired one.
    pub recording: Option<RecordingCoordinator>,
    /// The update service seam, when wired (RE9 RT93).
    pub update: Option<&'a dyn UpdateService>,
}

/// Route one admin op name after the dispatcher's envelope and tier gates.
///
/// An op outside the frozen 17 returns `invalid_request` with
/// [`ERROR_UNSUPPORTED_OP`]. A frozen op whose handler belongs to a later task,
/// or a landed op whose state root is not wired, returns an honest typed
/// `unavailable` value; it never reports success.
///
/// # Errors
///
/// Return `invalid_request` for an op outside the frozen 17, a non-string
/// `args.session_id` on `preview.get`, malformed `permissions.ensure`,
/// `permissions.guide`, `settings.set` or `recording.*` arguments, a
/// non-boolean `args.enabled`, or an unreadable existing settings file.
pub fn route_op(
    op_name: &str,
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(op) = AdminOp::parse(op_name) else {
        return Err(ProtocolError::invalid_request(ERROR_UNSUPPORTED_OP));
    };
    dispatch_op(op, object, context)
}

/// Route one frozen admin op to its handler.
///
/// The dispatcher checks the admin-tier gate before this call. Op handlers for
/// subsystems owned by later tasks, and landed handlers without a wired state
/// root, return an honest typed `unavailable` value.
///
/// # Errors
///
/// Return `invalid_request` when `preview.get` receives a non-string
/// `args.session_id`, `permissions.*` receives malformed arguments,
/// `recording.*` receives malformed arguments, `settings.*` receives
/// malformed arguments or an unreadable settings file, or `mcp.safari.*`
/// receives malformed arguments.
pub fn dispatch_op(
    op: AdminOp,
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    match op {
        AdminOp::StatusGet => status_get(context, object),
        AdminOp::PermissionsEnsure => permissions_ensure(object, context),
        AdminOp::PermissionsGuide => permissions_guide(object, context),
        AdminOp::DesktopAccessSet => desktop_access_set(object, context),
        AdminOp::PreviewGet => preview_get(object, context.preview),
        AdminOp::McpSafariGet => mcp_safari_get(object, context),
        AdminOp::McpSafariSet => mcp_safari_set(object, context),
        AdminOp::McpSafariCheck => Ok(mcp_safari_check(context)),
        AdminOp::McpSafariEnable => mcp_safari_enable(object, context),
        AdminOp::RecordingStart => recording_start(object, context),
        AdminOp::RecordingStop => recording_stop(object, context),
        AdminOp::RecordingDiscard => recording_discard(object, context),
        AdminOp::RecordingStatus => recording_status_reply(context),
        AdminOp::UpdateCheck => update_check(context),
        AdminOp::UpdatePrepare => update_prepare(object, context),
        AdminOp::SettingsGet => settings_get(context),
        AdminOp::SettingsSet => settings_set(object, context),
    }
}

/// Return the `status.get` value with real seams and honest typed states.
///
/// Runtime version, permissions, the watchdog status, desktop access and the
/// detected agents come from the existing seams. Recording reads the wired
/// coordinator's live-or-idle state; update belongs to RE9 and reports an
/// honest typed state until that subsystem lands. `args.refresh_agents: true`
/// recomputes the agent report; absent or false uses the per-host cached
/// detection.
///
/// # Errors
///
/// Return `invalid_request` when `args.refresh_agents` is present and not a
/// boolean.
pub fn status_get(
    context: &AdminContext<'_>,
    object: &Map<String, Value>,
) -> Result<Value, ProtocolError> {
    let refresh = admin_args_bool(object, "refresh_agents", ERROR_ARGS_REFRESH_AGENTS)?;
    Ok(json!({
        "ok": true,
        "runtime_version": context.runtime_version,
        "status": RuntimeStatus::from_watchdog(context.watchdog_status).as_str(),
        "permissions": permissions_value(context),
        "desktop_access": desktop_access_value(context),
        "agents": agents_value(context, refresh),
        "recording": recording_status_value(context),
        "update": {"state": SubsystemState::Unknown.as_str()},
    }))
}

/// Return the persisted desktop-access state, or `unknown` without a readable file.
///
/// An absent file yields the enabled default. A malformed or incompatible
/// file is never rewritten and reports `unknown`.
fn desktop_access_value(context: &AdminContext<'_>) -> Value {
    let Some(root) = context.state_root else {
        return json!({"state": SubsystemState::Unknown.as_str()});
    };
    match access::read_json_or_default::<DesktopAccessFile>(
        &root.join(DESKTOP_ACCESS_FILE),
        DESKTOP_ACCESS_VERSION,
    ) {
        Ok(file) => json!({
            "state": SubsystemState::Available.as_str(),
            "enabled": file.enabled,
        }),
        Err(_) => json!({"state": SubsystemState::Unknown.as_str()}),
    }
}

/// Handle `desktop_access.set`: persist the toggle in the versioned envelope.
///
/// Without a wired state root the op keeps the honest `not_implemented`
/// fallback.
///
/// # Errors
///
/// Return `invalid_request` when `args.enabled` is missing or not a boolean,
/// or when the state file cannot be written.
fn desktop_access_set(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(root) = context.state_root else {
        return Ok(not_implemented_value(AdminOp::DesktopAccessSet));
    };
    let enabled = admin_args_enabled(object)?;
    let file = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled,
        updated_at: current_timestamp(),
    };
    // The frozen error catalogue has no storage error code, so a state-write
    // failure reports invalid_request with the access error text.
    access::atomic_write_json(&root.join(DESKTOP_ACCESS_FILE), &file)
        .map_err(|error| ProtocolError::invalid_request(error.to_string()))?;
    Ok(json!({"ok": true, "enabled": enabled}))
}

/// The recognized fields of a `settings.set` partial update.
#[derive(Debug, Default, PartialEq, Eq)]
struct SettingsPatch {
    launch_at_login: Option<bool>,
    menu_bar_icon: Option<String>,
}

/// Build the persisted settings reply with effective default values.
fn settings_value(file: &SettingsFile) -> Value {
    json!({
        "ok": true,
        "launch_at_login": file.effective_launch_at_login(),
        "menu_bar_icon": file.effective_menu_bar_icon(),
        "recording_limit_s": file.effective_recording_limit_s(),
    })
}

/// Handle `settings.get`: return the effective settings values.
///
/// Without a wired state root the op keeps the honest `not_implemented`
/// fallback. An absent or legacy file yields the defaults without writing the
/// file. A malformed or version-mismatched file is never rewritten and
/// reports a typed `invalid_request`.
///
/// # Errors
///
/// Return `invalid_request` when the existing state file cannot be read or is
/// not a supported versioned settings envelope.
fn settings_get(context: &AdminContext<'_>) -> Result<Value, ProtocolError> {
    let Some(root) = context.state_root else {
        return Ok(not_implemented_value(AdminOp::SettingsGet));
    };
    let path = root.join(SETTINGS_FILE);
    let file = access::read_settings(&path)
        .map_err(|error| ProtocolError::invalid_request(error.to_string()))?;
    Ok(settings_value(&file))
}

/// Parse and validate the `settings.set` partial update.
///
/// # Errors
///
/// Return `invalid_request` when `args` is not an object, contains an unknown
/// key (including `recording_limit_s` or `version`), has a non-boolean
/// `launch_at_login`, has a `menu_bar_icon` outside the allow-list, or names
/// no recognized field.
fn parse_settings_patch(object: &Map<String, Value>) -> Result<SettingsPatch, ProtocolError> {
    let args = match object.get("args") {
        None => return Err(ProtocolError::invalid_request(ERROR_ARGS_SETTINGS_EMPTY)),
        Some(Value::Object(args)) => args,
        Some(_) => return Err(ProtocolError::invalid_request(ERROR_ARGS_OBJECT)),
    };
    let mut patch = SettingsPatch::default();
    for (key, value) in args {
        match key.as_str() {
            "launch_at_login" => {
                let Some(flag) = value.as_bool() else {
                    return Err(ProtocolError::invalid_request(ERROR_ARGS_LAUNCH_AT_LOGIN));
                };
                patch.launch_at_login = Some(flag);
            }
            "menu_bar_icon" => {
                let Some(icon) = value.as_str() else {
                    return Err(ProtocolError::invalid_request(ERROR_ARGS_MENU_BAR_ICON));
                };
                if !access::is_valid_menu_bar_icon(icon) {
                    return Err(ProtocolError::invalid_request(ERROR_ARGS_MENU_BAR_ICON));
                }
                patch.menu_bar_icon = Some(icon.to_owned());
            }
            other => {
                return Err(ProtocolError::invalid_request(format!(
                    "unknown arg: {other}"
                )));
            }
        }
    }
    if patch.launch_at_login.is_none() && patch.menu_bar_icon.is_none() {
        return Err(ProtocolError::invalid_request(ERROR_ARGS_SETTINGS_EMPTY));
    }
    Ok(patch)
}

/// Handle `settings.set`: merge a partial update into `settings.json`.
///
/// Without a wired state root the op keeps the honest `not_implemented`
/// fallback. The existing `recording_limit_s` and `version` are preserved and
/// are never writable through this op.
///
/// # Errors
///
/// Return `invalid_request` when the arguments are malformed or when the
/// existing state file cannot be read or written.
fn settings_set(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(root) = context.state_root else {
        return Ok(not_implemented_value(AdminOp::SettingsSet));
    };
    let patch = parse_settings_patch(object)?;
    let path = root.join(SETTINGS_FILE);
    let mut file = access::read_settings(&path)
        .map_err(|error| ProtocolError::invalid_request(error.to_string()))?;
    if let Some(launch_at_login) = patch.launch_at_login {
        file.launch_at_login = Some(launch_at_login);
    }
    if let Some(menu_bar_icon) = patch.menu_bar_icon {
        file.menu_bar_icon = Some(menu_bar_icon);
    }
    access::atomic_write_json(&path, &file)
        .map_err(|error| ProtocolError::invalid_request(error.to_string()))?;
    Ok(settings_value(&file))
}

fn agents_value(context: &AdminContext<'_>, refresh: bool) -> Value {
    match context.safari {
        Some(safari) => {
            let report = if refresh {
                safari.refresh_detection()
            } else {
                safari.detect()
            };
            let detected: Vec<Value> = report.agents.iter().map(agent_summary_json).collect();
            json!({
                "state": SubsystemState::Available.as_str(),
                "detected": detected,
            })
        }
        None => json!({"state": SubsystemState::Unknown.as_str()}),
    }
}

fn agent_summary_json(detection: &AgentDetection) -> Value {
    json!({
        "agent": detection.agent.as_str(),
        "display_name": detection.agent.display_name(),
        "ownership": detection.ownership.as_str(),
        "owned": detection.owned,
        "enabled": detection.enabled,
        "copy_only": detection.copy_only,
    })
}

fn agent_detail_json(detection: &AgentDetection) -> Value {
    json!({
        "agent": detection.agent.as_str(),
        "display_name": detection.agent.display_name(),
        "adapter": detection.adapter.as_str(),
        "host_path": detection.host_path.display().to_string(),
        "ownership": detection.ownership.as_str(),
        "owned": detection.owned,
        "enabled": detection.enabled,
        "copy_only": detection.copy_only,
        "diff": detection.diff,
        "error": detection.error,
    })
}

/// Build the status line naming both Safari pane labels and the agents.
#[must_use]
pub fn safari_status_line(configured: &[&str]) -> String {
    let agents = if configured.is_empty() {
        "none".to_owned()
    } else {
        configured.join(", ")
    };
    format!(
        "Configured agents: {agents}. Enable Safari automation in {SAFARI_PANE_WEB_DEVELOPER} and {SAFARI_PANE_REMOTE_AUTOMATION}."
    )
}

fn safari_unavailable_value(op: &str) -> Value {
    json!({
        "ok": false,
        "op": op,
        "state": SubsystemState::Unavailable.as_str(),
        "reason": REASON_SAFARI_UNAVAILABLE,
        "error": format!("{op} requires the Safari admin seam"),
    })
}

fn mcp_safari_get(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(safari) = context.safari else {
        return Ok(safari_unavailable_value("mcp.safari.get"));
    };
    let refresh = admin_args_bool(object, "refresh", ERROR_ARGS_REFRESH)?;
    let report = if refresh {
        safari.refresh_detection()
    } else {
        safari.detect()
    };
    let agents: Vec<Value> = report.agents.iter().map(agent_detail_json).collect();
    let configured: Vec<&str> = report
        .agents
        .iter()
        .filter(|entry| entry.ownership == Ownership::Equivalent && entry.enabled)
        .map(|entry| entry.agent.display_name())
        .collect();
    let status = safari_status_line(&configured);
    Ok(json!({
        "ok": true,
        "enabled": !configured.is_empty(),
        "agents": agents,
        "status": status,
        "panes": {
            "web_developer_features": SAFARI_PANE_WEB_DEVELOPER,
            "remote_automation": SAFARI_PANE_REMOTE_AUTOMATION,
        },
    }))
}

fn admin_args_object(object: &Map<String, Value>) -> Option<&Map<String, Value>> {
    object.get("args").and_then(Value::as_object)
}

fn admin_args_bool(
    object: &Map<String, Value>,
    key: &str,
    error: &'static str,
) -> Result<bool, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get(key)) {
        None => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(ProtocolError::invalid_request(error)),
    }
}

fn admin_args_enabled(object: &Map<String, Value>) -> Result<bool, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get("enabled")) {
        Some(Value::Bool(enabled)) => Ok(*enabled),
        _ => Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED)),
    }
}

fn admin_args_agents(object: &Map<String, Value>) -> Result<Option<Vec<AgentId>>, ProtocolError> {
    let Some(args) = admin_args_object(object) else {
        return Ok(None);
    };
    match args.get("agents") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .and_then(AgentId::parse)
                    .ok_or_else(|| ProtocolError::invalid_request(ERROR_ARGS_AGENTS))
            })
            .collect::<Result<Vec<AgentId>, ProtocolError>>()
            .map(Some),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ARGS_AGENTS)),
    }
}

fn apply_result_json(agent: AgentId, result: Result<ApplyResult, AdapterError>) -> Value {
    match result {
        Ok(apply) => json!({
            "agent": agent.as_str(),
            "outcome": apply.outcome.as_str(),
            "path": apply.path.display().to_string(),
            "journal_id": apply.journal_id,
        }),
        Err(AdapterError::Conflict(conflict)) => json!({
            "agent": agent.as_str(),
            "outcome": Outcome::Conflict.as_str(),
            "ownership": Ownership::Conflict.as_str(),
            "diff": conflict.diff,
            "refused": true,
        }),
        Err(error) => json!({
            "agent": agent.as_str(),
            "outcome": Outcome::Refused.as_str(),
            "error": error.to_string(),
        }),
    }
}

fn skipped_absent_json(agent: AgentId) -> Value {
    json!({
        "agent": agent.as_str(),
        "outcome": Outcome::SkippedAbsent.as_str(),
    })
}

fn mcp_safari_set(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(safari) = context.safari else {
        return Ok(safari_unavailable_value("mcp.safari.set"));
    };
    let enabled = admin_args_enabled(object)?;
    let filter = admin_args_agents(object)?;
    // Mutations take a fresh detection view; each apply invalidates the host
    // cache so the next cached read sees the new configuration.
    let report = safari.refresh_detection();
    let mut results = Vec::new();
    let mut journal_id: Option<String> = None;
    match filter {
        Some(requested) => {
            for agent in requested {
                if report.get(agent).is_none() {
                    results.push(skipped_absent_json(agent));
                    continue;
                }
                let result = safari.apply_agent(agent, enabled);
                if let Ok(apply) = &result {
                    if journal_id.is_none() {
                        journal_id = apply.journal_id.clone();
                    }
                }
                results.push(apply_result_json(agent, result));
            }
        }
        None => {
            for detection in &report.agents {
                let agent = detection.agent;
                let result = safari.apply_agent(agent, enabled);
                if let Ok(apply) = &result {
                    if journal_id.is_none() {
                        journal_id = apply.journal_id.clone();
                    }
                }
                results.push(apply_result_json(agent, result));
            }
        }
    }
    Ok(json!({
        "ok": true,
        "enabled": enabled,
        "journal_id": journal_id,
        "agents": results,
    }))
}

fn mcp_safari_check(context: &AdminContext<'_>) -> Value {
    let Some(safari) = context.safari else {
        return safari_unavailable_value("mcp.safari.check");
    };
    let state = safari.probe();
    json!({
        "ok": true,
        "state": state.as_str(),
        "label": state.label(),
        "user_initiated": true,
    })
}

fn mcp_safari_enable(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(safari) = context.safari else {
        return Ok(safari_unavailable_value("mcp.safari.enable"));
    };
    let enabled = admin_args_enabled(object)?;
    let outcome = safari.write_webdriver(enabled);
    Ok(enable_outcome_value(&outcome))
}

fn enable_outcome_value(outcome: &WriteOutcome) -> Value {
    match outcome.state {
        WriteState::Denied => json!({
            "ok": false,
            "error_code": ERROR_WEBDRIVER_PLIST_DENIED,
            "error": "Full Disk Access is required to write the Safari automation plist",
            "state": outcome.state.as_str(),
            "journal_id": outcome.journal_id,
            "recovery": {
                "error_code": ERROR_WEBDRIVER_PLIST_DENIED,
                "pane": FULL_DISK_ACCESS_PANE,
            },
        }),
        WriteState::Absent => json!({
            "ok": false,
            "reason": "webdriver_plist_absent",
            "error": "~/Library/WebDriver or com.apple.Safari.plist does not exist yet; nothing was written",
            "state": outcome.state.as_str(),
            "journal_id": outcome.journal_id,
            "recovery": {
                "path": "~/Library/WebDriver/com.apple.Safari.plist",
            },
        }),
        WriteState::Refused | WriteState::RolledBack => json!({
            "ok": false,
            "error": "the Safari automation plist was not written",
            "state": outcome.state.as_str(),
            "journal_id": outcome.journal_id,
        }),
        _ if outcome.restart_required => json!({
            "ok": false,
            "error_code": ERROR_SAFARI_RESTART_REQUIRED,
            "error": RESTART_DIALOG_TITLE,
            "state": outcome.state.as_str(),
            "journal_id": outcome.journal_id,
            "safari_restart_required": true,
            "dialog": {
                "title": RESTART_DIALOG_TITLE,
                "buttons": RESTART_DIALOG_BUTTONS,
            },
        }),
        _ => json!({
            "ok": true,
            "state": outcome.state.as_str(),
            "journal_id": outcome.journal_id,
            "safari_restart_required": false,
        }),
    }
}

/// Return the permission fields from the runtime or platform seam, or the honest state.
fn permissions_value(context: &AdminContext<'_>) -> Value {
    if let Some(runtime) = context.permission_runtime {
        let values = runtime.probe();
        return json!({
            "state": SubsystemState::Available.as_str(),
            "accessibility": values.accessibility,
            "screen_recording": values.screen_recording,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": full_disk_access_token(runtime),
        });
    }
    match context.permissions {
        Some(permissions) => {
            let status = permissions.status();
            // The bare seam has no Full Disk Access probe, so it reports the
            // same `unknown` token as a failed probe to keep the four-field shape.
            json!({
                "state": SubsystemState::Available.as_str(),
                "accessibility": status.accessibility,
                "screen_recording": status.screen_recording,
                "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
                "full_disk_access": SubsystemState::Unknown.as_str(),
            })
        }
        None => json!({"state": SubsystemState::Unavailable.as_str()}),
    }
}

/// Return the current Full Disk Access wire token, or `unknown` when the probe fails.
fn full_disk_access_token(runtime: &PermissionRuntime) -> &'static str {
    full_disk_access_wire_token(runtime.full_disk_access())
}

/// Map one Full Disk Access probe result to its wire token.
fn full_disk_access_wire_token(
    result: Result<FullDiskAccessState, FullDiskAccessError>,
) -> &'static str {
    match result {
        Ok(state) => state.as_str(),
        Err(_) => SubsystemState::Unknown.as_str(),
    }
}

/// Build the Full Disk Access recovery record with no retry-after.
fn fda_recovery_value() -> Value {
    json!({
        "error_code": ERROR_WEBDRIVER_PLIST_DENIED,
        "tcc_service": TCC_SERVICE_ALL_FILES,
        "pane": FULL_DISK_ACCESS_PANE,
    })
}

/// Parse the required `permissions.ensure` request fields.
///
/// # Errors
///
/// Return `invalid_request` when `needs_ax` or `needs_screen` is missing or not
/// a boolean, when `needs_fda` is present and not a boolean, or when
/// `timeout_ms` is present and not a positive integer.
fn parse_ensure_request(object: &Map<String, Value>) -> Result<EnsureRequest, ProtocolError> {
    Ok(EnsureRequest {
        needs_ax: admin_required_bool(object, "needs_ax", ERROR_ARGS_NEEDS_AX)?,
        needs_screen: admin_required_bool(object, "needs_screen", ERROR_ARGS_NEEDS_SCREEN)?,
        needs_fda: admin_args_bool(object, "needs_fda", ERROR_ARGS_NEEDS_FDA)?,
        timeout_ms: admin_args_timeout_ms(object)?,
    })
}

fn admin_required_bool(
    object: &Map<String, Value>,
    key: &str,
    error: &'static str,
) -> Result<bool, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get(key)) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(ProtocolError::invalid_request(error)),
    }
}

fn admin_args_timeout_ms(object: &Map<String, Value>) -> Result<u64, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get("timeout_ms")) {
        None => Ok(cu_macos::permissions::DEFAULT_TIMEOUT_MS),
        Some(Value::Number(number)) => match number.as_u64() {
            Some(value) if value > 0 => Ok(value),
            _ => Err(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS)),
        },
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS)),
    }
}

fn admin_args_guide_kind(object: &Map<String, Value>) -> Result<GuideKind, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get("kind")) {
        Some(Value::String(name)) => GuideKind::parse(name)
            .ok_or_else(|| ProtocolError::invalid_request(ERROR_ARGS_GUIDE_KIND)),
        _ => Err(ProtocolError::invalid_request(ERROR_ARGS_GUIDE_KIND)),
    }
}

/// Handle `permissions.ensure`: wait, then report the current values.
///
/// Without a wired runtime the op keeps the honest `not_implemented` fallback.
/// A timeout still reports the current values with `ok: true`. `needs_fda`
/// adds the `full_disk_access` field after the waiter completes because Full
/// Disk Access never prompts and never blocks the waiter.
///
/// # Errors
///
/// Return `invalid_request` when `needs_ax` or `needs_screen` is missing or not
/// a boolean, when `needs_fda` is present and not a boolean, or when
/// `timeout_ms` is present and not a positive integer.
fn permissions_ensure(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(runtime) = context.permission_runtime else {
        return Ok(not_implemented_value(AdminOp::PermissionsEnsure));
    };
    let request = parse_ensure_request(object)?;
    let outcome = runtime.ensure(&request);
    let values = match outcome {
        EnsureOutcome::Satisfied(values) | EnsureOutcome::TimedOut(values) => values,
    };
    let mut result = Map::new();
    result.insert("ok".to_owned(), Value::Bool(true));
    result.insert(
        "accessibility".to_owned(),
        Value::Bool(values.accessibility),
    );
    result.insert(
        "screen_recording".to_owned(),
        Value::Bool(values.screen_recording),
    );
    result.insert(
        "input_monitoring".to_owned(),
        json!(INPUT_MONITORING_NOT_REQUIRED),
    );
    if request.needs_fda {
        let fda = runtime.full_disk_access();
        result.insert(
            "full_disk_access".to_owned(),
            json!(full_disk_access_wire_token(fda)),
        );
        if fda == Ok(FullDiskAccessState::Denied) {
            result.insert("recovery".to_owned(), fda_recovery_value());
        }
    }
    Ok(Value::Object(result))
}

/// Handle `permissions.guide`: return the OS-aware variant, pane and values.
///
/// Without a wired runtime the op keeps the honest `not_implemented` fallback.
///
/// # Errors
///
/// Return `invalid_request` when `args.kind` is missing or not
/// `"accessibility"`.
fn permissions_guide(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(runtime) = context.permission_runtime else {
        return Ok(not_implemented_value(AdminOp::PermissionsGuide));
    };
    let kind = admin_args_guide_kind(object)?;
    let guide = runtime.guide(kind);
    Ok(json!({
        "ok": true,
        "variant": guide.variant.as_str(),
        "pane": guide.pane.as_str(),
        "permissions": {
            "accessibility": guide.values.accessibility,
            "screen_recording": guide.values.screen_recording,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": full_disk_access_token(runtime),
        },
    }))
}

/// Route `preview.get` to the RT34 frame store with its `args.session_id` rule.
///
/// # Errors
///
/// Return `invalid_request` when `args.session_id` is present and not a string.
fn preview_get(
    object: &Map<String, Value>,
    preview: &PreviewStore,
) -> Result<Value, ProtocolError> {
    let session_id = admin_args_session_id(object)?;
    // The dispatcher checked the admin-tier gate before op routing, so the
    // RT34 store gate is already satisfied here.
    Ok(preview.preview_get_value(session_id, &|| true))
}

/// Read `args.session_id` only; the top-level field authenticates the connection.
fn admin_args_session_id(object: &Map<String, Value>) -> Result<Option<&str>, ProtocolError> {
    let Some(args) = object.get("args").and_then(Value::as_object) else {
        return Ok(None);
    };
    match args.get("session_id") {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str())),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ARGS_SESSION_ID)),
    }
}

/// Build the minimal `recording.status` fields (`OPEN-5`) from a reply.
fn recording_status_map(reply: &StatusReply) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert(
        "state".to_owned(),
        Value::String(reply.state.as_str().to_owned()),
    );
    if let Some(session_id) = &reply.session_id {
        fields.insert("session_id".to_owned(), Value::String(session_id.clone()));
    }
    if let Some(started_at_ms) = reply.started_at_ms {
        fields.insert("started_at_ms".to_owned(), json!(started_at_ms));
    }
    if let Some(end_reason) = &reply.end_reason {
        fields.insert("end_reason".to_owned(), Value::String(end_reason.clone()));
    }
    fields
}

/// Return the `status.get.recording` value from coordinator state.
fn recording_status_value(context: &AdminContext<'_>) -> Value {
    match context.recording.as_ref() {
        Some(coordinator) => Value::Object(recording_status_map(&coordinator.status())),
        None => json!({"state": SubsystemState::Idle.as_str()}),
    }
}

/// Build the typed failure value for a recording error.
fn recording_error_value(error: RecordingError) -> Value {
    json!({
        "ok": false,
        "error_code": error.as_str(),
        "error": error.message(),
    })
}

/// Handle `recording.start`: enforce consent, then start one live session.
///
/// Without a wired coordinator the op keeps the honest `not_implemented`
/// fallback.
///
/// # Errors
///
/// Return `invalid_request` when `args.task_only` is present and not a boolean.
fn recording_start(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(coordinator) = context.recording.as_ref() else {
        return Ok(not_implemented_value(AdminOp::RecordingStart));
    };
    let task_only = admin_args_bool(object, "task_only", ERROR_ARGS_TASK_ONLY)?;
    let consent =
        ConsentDecision::from_value(admin_args_object(object).and_then(|args| args.get("consent")));
    match coordinator.start(consent, task_only) {
        Ok(reply) => Ok(json!({
            "ok": true,
            "session_id": reply.session_id,
            "started_at_ms": reply.started_at_ms,
        })),
        Err(error) => Ok(recording_error_value(error)),
    }
}

/// Handle `recording.stop`: stop the named live session.
///
/// Without a wired coordinator the op keeps the honest `not_implemented`
/// fallback.
///
/// # Errors
///
/// Return `invalid_request` when `args.session_id` is missing or not a string.
fn recording_stop(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(coordinator) = context.recording.as_ref() else {
        return Ok(not_implemented_value(AdminOp::RecordingStop));
    };
    let session_id = admin_required_session_id(object)?;
    match coordinator.stop(session_id) {
        Ok(reply) => Ok(json!({
            "ok": true,
            "session_id": reply.session_id,
            "started_at_ms": reply.started_at_ms,
            "ended_at_ms": reply.ended_at_ms,
        })),
        Err(error) => Ok(recording_error_value(error)),
    }
}

/// Handle `recording.discard`: remove the named live session after confirmation.
///
/// Without a wired coordinator the op keeps the honest `not_implemented`
/// fallback.
///
/// # Errors
///
/// Return `invalid_request` when `args.session_id` is missing or not a string,
/// or when `args.confirm` is not `true`.
fn recording_discard(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(coordinator) = context.recording.as_ref() else {
        return Ok(not_implemented_value(AdminOp::RecordingDiscard));
    };
    let session_id = admin_required_session_id(object)?;
    admin_required_confirm(object)?;
    match coordinator.discard(session_id, true) {
        Ok(reply) => Ok(json!({"ok": true, "session_id": reply.session_id})),
        Err(error) => Ok(recording_error_value(error)),
    }
}

/// Handle `recording.status`: report the coordinator's live-or-idle state.
///
/// Without a wired coordinator the op keeps the honest `not_implemented`
/// fallback.
///
/// # Errors
///
/// The handler never returns an error.
fn recording_status_reply(context: &AdminContext<'_>) -> Result<Value, ProtocolError> {
    let Some(coordinator) = context.recording.as_ref() else {
        return Ok(not_implemented_value(AdminOp::RecordingStatus));
    };
    let mut fields = recording_status_map(&coordinator.status());
    fields.insert("ok".to_owned(), Value::Bool(true));
    Ok(Value::Object(fields))
}

fn admin_required_session_id(object: &Map<String, Value>) -> Result<&str, ProtocolError> {
    match admin_args_session_id(object)? {
        Some(session_id) => Ok(session_id),
        None => Err(ProtocolError::invalid_request(
            ERROR_ARGS_SESSION_ID_REQUIRED,
        )),
    }
}

fn admin_required_confirm(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get("confirm")) {
        Some(Value::Bool(true)) => Ok(()),
        _ => Err(ProtocolError::invalid_request(ERROR_ARGS_CONFIRM)),
    }
}

/// Handle `update.check`: the user-initiated release check.
///
/// # Errors
///
/// The handler never returns a protocol error.
fn update_check(context: &AdminContext<'_>) -> Result<Value, ProtocolError> {
    let Some(update) = context.update else {
        return Ok(not_implemented_value(AdminOp::UpdateCheck));
    };
    Ok(match update.check() {
        Ok(CheckOutcome::Available(info)) => json!({
            "ok": true,
            "state": "available",
            "version": info.version,
            "asset_url": info.asset_url,
            "sha256": info.sha256,
            "signature_url": info.signature_url,
        }),
        Ok(CheckOutcome::UpToDate) => json!({"ok": true, "state": "up-to-date"}),
        Err(error) => update_failed_value(error),
    })
}

/// Handle `update.prepare`: validate arguments, re-verify and stage.
///
/// # Errors
///
/// Return `invalid_request` when one of `args.version`, `args.asset_url`,
/// `args.sha256` or `args.signature_url` is missing, empty or not a string.
fn update_prepare(
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    let Some(update) = context.update else {
        return Ok(not_implemented_value(AdminOp::UpdatePrepare));
    };
    let request = update_prepare_request(object)?;
    Ok(match update.prepare(&request) {
        Ok(()) => json!({"ok": true, "state": "available", "staged": true}),
        Err(error) => update_failed_value(error),
    })
}

fn update_prepare_request(object: &Map<String, Value>) -> Result<PrepareRequest, ProtocolError> {
    Ok(PrepareRequest {
        version: admin_required_non_empty_string(object, "version", ERROR_ARGS_UPDATE_VERSION)?
            .to_owned(),
        asset_url: admin_required_non_empty_string(
            object,
            "asset_url",
            ERROR_ARGS_UPDATE_ASSET_URL,
        )?
        .to_owned(),
        sha256: admin_required_non_empty_string(object, "sha256", ERROR_ARGS_UPDATE_SHA256)?
            .to_owned(),
        signature_url: admin_required_non_empty_string(
            object,
            "signature_url",
            ERROR_ARGS_UPDATE_SIGNATURE_URL,
        )?
        .to_owned(),
    })
}

fn admin_required_non_empty_string<'a>(
    object: &'a Map<String, Value>,
    key: &str,
    error: &'static str,
) -> Result<&'a str, ProtocolError> {
    match admin_args_object(object).and_then(|args| args.get(key)) {
        Some(Value::String(text)) if !text.is_empty() => Ok(text.as_str()),
        _ => Err(ProtocolError::invalid_request(error)),
    }
}

fn update_failed_value(error: UpdateError) -> Value {
    json!({
        "ok": false,
        "state": "failed",
        "error_code": error.error_code(),
        "error": error.message(),
    })
}

/// Return the honest typed value for a frozen op whose handler has not landed.
fn not_implemented_value(op: AdminOp) -> Value {
    let name = op.as_str();
    json!({
        "ok": false,
        "op": name,
        "state": SubsystemState::Unavailable.as_str(),
        "reason": REASON_NOT_IMPLEMENTED,
        "error": format!("{name} is not implemented in this runtime"),
    })
}

/// The preview states served to the shell (`UI-DATA-MAP.md` §3.7/§5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewState {
    /// A decodable frame exists for the live session.
    Live,
    /// No live session currently exists.
    Waiting,
    /// The explicitly requested session is absent/ended or its frame is undecodable.
    Unavailable,
}

impl PreviewState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Waiting => "waiting",
            Self::Unavailable => "unavailable",
        }
    }
}

/// One `preview.get` result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewReply {
    /// The state rendered by the shell.
    pub state: PreviewState,
    /// The latest JPEG frame, when `live`.
    pub frame_jpeg: Option<Vec<u8>>,
}

/// The refusal when a non-admin peer calls `preview.get`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewError {
    /// The op is restricted to app-identity (admin-tier) peers.
    Refused,
}

/// The in-memory latest-frame-per-live-session store data.
#[derive(Debug, Default)]
struct PreviewData {
    live: HashSet<String>,
    ended: HashSet<String>,
    frames: HashMap<String, Vec<u8>>,
    start_order: HashMap<String, u64>,
    next_order: u64,
}

impl PreviewData {
    /// Build the reply for a live session's current frame.
    fn live_reply(&self, session_id: &str) -> PreviewReply {
        match self.frames.get(session_id) {
            Some(frame) if decodable_jpeg(frame) => PreviewReply {
                state: PreviewState::Live,
                frame_jpeg: Some(frame.clone()),
            },
            Some(_) => PreviewReply {
                state: PreviewState::Unavailable,
                frame_jpeg: None,
            },
            None => PreviewReply {
                state: PreviewState::Waiting,
                frame_jpeg: None,
            },
        }
    }

    /// Return the most recently started live session, deterministically.
    fn latest_live_session(&self) -> Option<&str> {
        self.live
            .iter()
            .filter_map(|session_id| {
                self.start_order
                    .get(session_id)
                    .map(|order| (*order, session_id.as_str()))
            })
            .max_by_key(|(order, _)| *order)
            .map(|(_, session_id)| session_id)
    }
}

/// The in-memory latest-frame-per-live-session store.
///
/// Clones share one process-wide store, so a frame written on one connection
/// is visible to `preview.get` on another connection.
#[derive(Debug, Clone, Default)]
pub struct PreviewStore {
    inner: Arc<Mutex<PreviewData>>,
}

impl PreviewStore {
    /// Create an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty shared store handle for all connection threads.
    #[must_use]
    pub fn shared() -> Self {
        Self::default()
    }

    /// Lock the shared store data, recovering from a poisoned lock.
    fn lock(&self) -> MutexGuard<'_, PreviewData> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Mark a session live.
    ///
    /// The recording coordinator's preview producer calls this when a session
    /// starts and [`Self::end_session`] on every stop path (RT150).
    pub fn start_session(&self, session_id: &str) {
        let mut data = self.lock();
        let order = data.next_order;
        data.ended.remove(session_id);
        data.live.insert(session_id.to_owned());
        data.start_order.insert(session_id.to_owned(), order);
        data.next_order = order.saturating_add(1);
    }

    /// Record the latest bounded frame for a live session.
    ///
    /// Return `false` when the session is not live; an ended session never
    /// receives a frame.
    pub fn put_frame(&self, session_id: &str, frame: Vec<u8>) -> bool {
        let mut data = self.lock();
        if !data.live.contains(session_id) {
            return false;
        }
        data.frames.insert(session_id.to_owned(), frame);
        true
    }

    /// Clear a session's frame and remove it from the live set.
    pub fn end_session(&self, session_id: &str) {
        let mut data = self.lock();
        data.live.remove(session_id);
        data.frames.remove(session_id);
        data.start_order.remove(session_id);
        data.ended.insert(session_id.to_owned());
    }

    /// Serve `preview.get` behind the app-identity gate seam.
    ///
    /// The state mapping is: frame → `live`; no live session → `waiting`;
    /// explicitly requested absent/ended session or an undecodable frame →
    /// `unavailable`.
    ///
    /// # Errors
    ///
    /// Return [`PreviewError::Refused`] when `gate` returns `false`.
    pub fn preview_get(
        &self,
        session_id: Option<&str>,
        gate: &dyn Fn() -> bool,
    ) -> Result<PreviewReply, PreviewError> {
        if !gate() {
            return Err(PreviewError::Refused);
        }
        let data = self.lock();
        if let Some(session_id) = session_id {
            if !data.live.contains(session_id) {
                return Ok(PreviewReply {
                    state: PreviewState::Unavailable,
                    frame_jpeg: None,
                });
            }
            return Ok(data.live_reply(session_id));
        }
        let Some(session_id) = data.latest_live_session() else {
            return Ok(PreviewReply {
                state: PreviewState::Waiting,
                frame_jpeg: None,
            });
        };
        Ok(data.live_reply(session_id))
    }

    /// Build the `preview.get` wire reply.
    #[must_use]
    pub fn preview_get_value(&self, session_id: Option<&str>, gate: &dyn Fn() -> bool) -> Value {
        match self.preview_get(session_id, gate) {
            Ok(reply) => {
                let mut object = serde_json::Map::new();
                object.insert("ok".to_owned(), json!(true));
                object.insert("state".to_owned(), json!(reply.state.as_str()));
                if let Some(frame) = reply.frame_jpeg {
                    object.insert("frame_base64".to_owned(), json!(encode_base64(&frame)));
                }
                Value::Object(object)
            }
            Err(PreviewError::Refused) => json!({
                "ok": false,
                "error_code": "unauthorized",
                "error": "preview.get requires an admin-tier peer",
            }),
        }
    }

    /// Return the number of live sessions.
    #[must_use]
    pub fn live_session_count(&self) -> usize {
        self.lock().live.len()
    }
}

pub(crate) fn decodable_jpeg(frame: &[u8]) -> bool {
    frame.len() >= 2 && frame[0] == 0xFF && frame[1] == 0xD8
}

#[cfg(test)]
mod tests;
