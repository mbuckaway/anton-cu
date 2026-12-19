// SPDX-License-Identifier: LicenseRef-Proprietary

//! Memory-only preview frame store, the frozen admin op table and `status.get`
//! (RE3 RT34, RE5 RT53).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use cu_core::attachment::encode_base64;
use cu_core::platform::Permissions;
use cu_core::uds::dispatch::ProtocolError;
use serde_json::{Map, Value, json};

use crate::watchdog::WatchdogStatus;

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

/// The frozen ops owned by later tasks: `settings.*` (RT66) and `mcp.safari.*` (RE6).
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
    /// `settings.get` (owned by RT66).
    SettingsGet,
    /// `settings.set` (owned by RT66).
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
    /// The shared memory-only preview frame store.
    pub preview: &'a PreviewStore,
    /// The live watchdog status, or `None` when no watchdog is wired.
    pub watchdog_status: Option<WatchdogStatus>,
}

/// Route one admin op name after the dispatcher's envelope and tier gates.
///
/// An op outside the frozen 17 returns `invalid_request` with
/// [`ERROR_UNSUPPORTED_OP`]. A frozen op whose handler belongs to a later task
/// returns an honest typed `unavailable` value; it never reports success.
///
/// # Errors
///
/// Return `invalid_request` for an op outside the frozen 17 or a non-string
/// `args.session_id` on `preview.get`.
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
/// subsystems owned by later tasks return an honest typed `unavailable` value.
///
/// # Errors
///
/// Return `invalid_request` when `preview.get` receives a non-string
/// `args.session_id`.
pub fn dispatch_op(
    op: AdminOp,
    object: &Map<String, Value>,
    context: &AdminContext<'_>,
) -> Result<Value, ProtocolError> {
    match op {
        AdminOp::StatusGet => Ok(status_get(context)),
        AdminOp::PreviewGet => preview_get(object, context.preview),
        AdminOp::PermissionsEnsure
        | AdminOp::PermissionsGuide
        | AdminOp::DesktopAccessSet
        | AdminOp::RecordingStart
        | AdminOp::RecordingStop
        | AdminOp::RecordingDiscard
        | AdminOp::RecordingStatus
        | AdminOp::UpdateCheck
        | AdminOp::UpdatePrepare
        | AdminOp::SettingsGet
        | AdminOp::SettingsSet
        | AdminOp::McpSafariGet
        | AdminOp::McpSafariSet
        | AdminOp::McpSafariCheck
        | AdminOp::McpSafariEnable => Ok(not_implemented_value(op)),
    }
}

/// Return the `status.get` value with real seams and honest typed states.
///
/// Runtime version, permissions and the watchdog status come from the
/// existing seams. Desktop access, detected agents, recording, and update
/// belong to RE6, RE7, RE8, and RE9 and report an honest typed state until
/// those subsystems land.
#[must_use]
pub fn status_get(context: &AdminContext<'_>) -> Value {
    json!({
        "ok": true,
        "runtime_version": context.runtime_version,
        "status": RuntimeStatus::from_watchdog(context.watchdog_status).as_str(),
        "permissions": permissions_value(context.permissions),
        "desktop_access": {"state": SubsystemState::Unknown.as_str()},
        "agents": {"state": SubsystemState::Unknown.as_str()},
        "recording": {"state": SubsystemState::Idle.as_str()},
        "update": {"state": SubsystemState::Unknown.as_str()},
    })
}

/// Return the permission fields from the platform seam, or the honest state.
fn permissions_value(permissions: Option<&dyn Permissions>) -> Value {
    match permissions {
        Some(permissions) => {
            let status = permissions.status();
            json!({
                "state": SubsystemState::Available.as_str(),
                "accessibility": status.accessibility,
                "screen_recording": status.screen_recording,
            })
        }
        None => json!({"state": SubsystemState::Unavailable.as_str()}),
    }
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

    /// Mark a session live (fake-session seam; RE8 binds the real coordinator).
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

fn decodable_jpeg(frame: &[u8]) -> bool {
    frame.len() >= 2 && frame[0] == 0xFF && frame[1] == 0xD8
}

#[cfg(test)]
mod tests;
