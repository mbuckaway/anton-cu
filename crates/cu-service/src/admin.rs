// SPDX-License-Identifier: LicenseRef-Proprietary

//! Memory-only preview frame store and the `preview.get` admin op (RE3 RT34).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use cu_core::attachment::encode_base64;
use serde_json::{Value, json};

/// The only admin tier type supported in RE3 (`type:"admin"`).
pub const ADMIN_TYPE: &str = "admin";

/// The admin envelope version supported by this runtime (`DESIGN.md` §6.4).
pub const ADMIN_VERSION: u64 = 1;

/// The preview operation name.
pub const PREVIEW_GET: &str = "preview.get";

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
