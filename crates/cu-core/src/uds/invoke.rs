// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `invoke` admission gate in the pinned order.
//!
//! The gate order is non-empty `request_id` -> session match -> method
//! membership -> duplicate guard -> approval -> positive `deadline_ms` ->
//! `arguments` re-encode (`{}` fallback) -> pending registration. The deadline
//! timer and asynchronous dispatch land with the request-lifecycle task.

use serde_json::{Map, Value};

use super::dispatch::{
    ERROR_ARGUMENTS, ERROR_DEADLINE, ERROR_DUPLICATE, ERROR_METHOD, ERROR_REQUEST_ID,
    ERROR_SESSION, ProtocolError,
};
use super::json::WireKeys;
use super::pending::Pending;
use crate::tools::registry::{self, UNKNOWN_TOOL_SENTINEL};

/// The per-connection admission state: auth flag, session id and pending map.
#[derive(Debug, Clone, Default)]
pub struct Session {
    authenticated: bool,
    session_id: String,
    pending: Pending,
    recording_task_id: Option<String>,
    owned_menu_owner: Option<String>,
    borrowed_menu_owner: Option<String>,
    cell_finished: bool,
    preserve_context_menu: bool,
}

impl Session {
    /// Create an unauthenticated session with an empty pending registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark the session authenticated with `session_id`.
    pub fn authenticate(&mut self, session_id: String) {
        self.authenticated = true;
        self.session_id = session_id;
    }

    /// Return whether the handshake admitted the session.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        self.authenticated
    }

    /// Return the session id that the handshake minted.
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Return the pending-request registry.
    #[must_use]
    pub fn pending(&self) -> &Pending {
        &self.pending
    }

    /// Return the pending-request registry mutably.
    pub fn pending_mut(&mut self) -> &mut Pending {
        &mut self.pending
    }

    /// Reserve a request id, or return false when it is already in flight.
    pub fn reserve(&mut self, request_id: &str) -> bool {
        if self.pending.is_in_flight(request_id) {
            return false;
        }
        self.pending.register(request_id);
        true
    }

    /// Mark a reserved request id completed.
    pub fn release(&mut self, request_id: &str) {
        let _ = self.pending.complete(request_id);
    }

    /// Record the session's recording task id.
    pub fn set_recording_task_id(&mut self, recording_task_id: Option<String>) {
        self.recording_task_id = recording_task_id;
    }

    /// Return the session's recording task id.
    #[must_use]
    pub fn recording_task_id(&self) -> Option<&str> {
        self.recording_task_id.as_deref()
    }

    /// Record the menu-owner token that this connection minted.
    pub fn set_owned_menu_owner(&mut self, token: String) {
        self.owned_menu_owner = Some(token);
    }

    /// Record the menu-owner token that this connection adopted.
    pub fn set_borrowed_menu_owner(&mut self, token: String) {
        self.borrowed_menu_owner = Some(token);
    }

    /// Return the owned menu-owner token.
    #[must_use]
    pub fn owned_menu_owner(&self) -> Option<&str> {
        self.owned_menu_owner.as_deref()
    }

    /// Return the adopted menu-owner token.
    #[must_use]
    pub fn borrowed_menu_owner(&self) -> Option<&str> {
        self.borrowed_menu_owner.as_deref()
    }

    /// Remove and return the owned menu-owner token.
    pub fn take_owned_menu_owner(&mut self) -> Option<String> {
        self.owned_menu_owner.take()
    }

    /// Return whether the connection finished its menu cell.
    #[must_use]
    pub fn cell_finished(&self) -> bool {
        self.cell_finished
    }

    /// Mark the menu cell finished and record whether it preserved the menu.
    pub fn mark_cell_finished(&mut self, preserve_context_menu: bool) {
        self.cell_finished = true;
        self.preserve_context_menu = preserve_context_menu;
    }

    /// Return whether the finished cell preserved the context menu.
    #[must_use]
    pub fn preserve_context_menu(&self) -> bool {
        self.preserve_context_menu
    }

    /// Return whether an owner or finished-cell connection cannot invoke tools.
    #[must_use]
    pub fn owner_blocked_from_invoke(&self) -> bool {
        self.owned_menu_owner.is_some() || self.cell_finished
    }
}

/// One admitted invoke request.
#[derive(Debug, Clone, PartialEq)]
pub struct InvokeRequest {
    /// The non-empty request id.
    pub request_id: String,
    /// The supported tool method name.
    pub method: String,
    /// The re-encoded arguments object.
    pub arguments: Map<String, Value>,
    /// The positive deadline in milliseconds.
    pub deadline_ms: i64,
}

/// Return the frozen tag for `method`, or the invalid sentinel `0x15`.
///
/// RD-19/D-22: the 21 frozen names resolve to their tags regardless of the
/// `debug-tap` feature; dispatch refuses a feature-off `debug_tap` with the
/// unknown-tool refusal.
#[must_use]
pub fn method_tag(method: &str) -> u8 {
    registry::resolve(method).map_or(UNKNOWN_TOOL_SENTINEL, |tag| tag.index())
}

/// Return whether `method` is one of the frozen 21 method names.
#[must_use]
pub fn is_supported_method(method: &str) -> bool {
    method_tag(method) != UNKNOWN_TOOL_SENTINEL
}

/// Read and require a non-empty string `request_id`.
///
/// # Errors
///
/// Return `invalid_request` with `request_id must be a non-empty string`.
pub fn read_request_id(object: &Map<String, Value>) -> Result<String, ProtocolError> {
    object
        .get(WireKeys::REQUEST_ID)
        .and_then(Value::as_str)
        .filter(|request_id| !request_id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_REQUEST_ID))
}

/// Require a `session_id` string matching `session_id`.
///
/// # Errors
///
/// Return `invalid_request` with `session_id does not match` when the field
/// is absent, empty, not a string, or differs from `session_id`.
pub fn check_session_id(
    session_id: &str,
    object: &Map<String, Value>,
) -> Result<(), ProtocolError> {
    let supplied = object
        .get(WireKeys::SESSION_ID)
        .and_then(Value::as_str)
        .filter(|supplied| !supplied.is_empty())
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_SESSION))?;
    if supplied != session_id {
        return Err(ProtocolError::invalid_request(ERROR_SESSION));
    }
    Ok(())
}

/// Require a positive integer `deadline_ms`.
///
/// # Errors
///
/// Return `invalid_request` with `deadline_ms must be a positive integer`.
pub fn check_deadline(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    positive_deadline_ms(object).map(|_| ())
}

/// Run the full `invoke` gate with the allow-all approval seam.
///
/// # Errors
///
/// Return the first failing gate's typed `ProtocolError`.
pub fn admit(
    session: &mut Session,
    object: &Map<String, Value>,
) -> Result<InvokeRequest, ProtocolError> {
    admit_with(session, object, |_, _| Ok(()))
}

/// Run the full `invoke` gate with an injected approval check.
///
/// # Errors
///
/// Return the first failing gate's typed `ProtocolError`, including the
/// approval check's refusal.
pub fn admit_with(
    session: &mut Session,
    object: &Map<String, Value>,
    approval: impl Fn(&str, Option<&str>) -> Result<(), ProtocolError>,
) -> Result<InvokeRequest, ProtocolError> {
    let request_id = read_request_id(object)?;
    check_session_id(session.session_id(), object)?;
    let method = object
        .get(WireKeys::METHOD)
        .and_then(Value::as_str)
        .filter(|method| is_supported_method(method))
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_METHOD))?;
    if session.pending().is_in_flight(&request_id) {
        return Err(ProtocolError::duplicate_request(ERROR_DUPLICATE));
    }
    let approval_token = object.get(WireKeys::APPROVAL_TOKEN).and_then(Value::as_str);
    approval(method, approval_token)?;
    let deadline_ms = positive_deadline_ms(object)?;
    let arguments = arguments(object)?;
    session.pending_mut().register_request(&request_id, method);
    Ok(InvokeRequest {
        request_id,
        method: method.to_owned(),
        arguments,
        deadline_ms,
    })
}

/// Read a positive integer `deadline_ms`.
fn positive_deadline_ms(object: &Map<String, Value>) -> Result<i64, ProtocolError> {
    object
        .get(WireKeys::DEADLINE_MS)
        .and_then(Value::as_i64)
        .filter(|deadline| *deadline > 0)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_DEADLINE))
}

/// Read the `arguments` object and re-encode it with the `{}` fallback.
fn arguments(object: &Map<String, Value>) -> Result<Map<String, Value>, ProtocolError> {
    match object.get(WireKeys::ARGUMENTS) {
        None => Ok(Map::new()),
        Some(Value::Object(arguments)) => Ok(reencode(arguments)),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ARGUMENTS)),
    }
}

/// Re-encode the arguments object, falling back to `{}` on an encode failure.
fn reencode(arguments: &Map<String, Value>) -> Map<String, Value> {
    serde_json::to_vec(arguments)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Map<String, Value>>(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
