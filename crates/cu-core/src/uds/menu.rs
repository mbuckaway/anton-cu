// SPDX-License-Identifier: LicenseRef-Proprietary

//! The menu-owner registry and the `finish_cell` handoff gate.
//!
//! A `hello` with `context_menu_owner: "create"` mints a 72-character token
//! from two uppercase hyphenated UUIDs with no separator. An existing token
//! is adopted only when the observation context and the session
//! `recording_task_id` match. The registry has no time-to-live and no
//! capacity limit. Logical close removes the owned token and leaves a
//! borrowed owner in place. `finish_cell` requires a live, open menu owner
//! with no in-flight request, takes an optional `preserve_context_menu` flag
//! and replies `{id, ok}`.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Map, Value};

use super::dispatch::ProtocolError;
use super::invoke::Session;
use super::json::WireKeys;

/// The `context_menu_owner` value that mints a fresh owner token.
pub const CREATE: &str = "create";

/// The wire key of the hello menu-owner field.
pub const CONTEXT_MENU_OWNER_KEY: &str = WireKeys::CONTEXT_MENU_OWNER;

/// The wire key of the optional handoff flag.
pub const PRESERVE_CONTEXT_MENU_KEY: &str = WireKeys::PRESERVE_CONTEXT_MENU;

/// The length of a menu-owner token in bytes.
pub const TOKEN_LEN: usize = 72;

/// The length of one uppercase hyphenated UUID in a token.
pub const UUID_TEXT_LEN: usize = 36;

/// The exact refusal when an existing owner cannot be resolved.
pub const ERROR_OWNER_UNAVAILABLE: &str =
    "context menu owner is unavailable or belongs to another observation context";

/// The exact refusal when `finish_cell` preconditions fail.
pub const ERROR_FINISH_CELL: &str =
    "finish_cell requires a live menu owner and no in-flight requests";

/// The byte length of [`ERROR_FINISH_CELL`].
pub const ERROR_FINISH_CELL_LEN: usize = 64;

/// An opaque 72-character menu-owner token.
///
/// The token is two uppercase hyphenated UUID strings concatenated with no
/// separator.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuToken(String);

impl MenuToken {
    /// Mint a fresh token from two uppercase hyphenated UUIDs.
    #[must_use]
    pub fn mint() -> Self {
        let first = uuid::Uuid::new_v4()
            .hyphenated()
            .to_string()
            .to_ascii_uppercase();
        let second = uuid::Uuid::new_v4()
            .hyphenated()
            .to_string()
            .to_ascii_uppercase();
        Self(format!("{first}{second}"))
    }

    /// Parse a wire token, returning `None` unless it has the exact shape.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if is_valid_token(text) {
            Some(Self(text.to_owned()))
        } else {
            None
        }
    }

    /// Return the token text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MenuToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Return whether `text` is two uppercase hyphenated UUIDs with no separator.
fn is_valid_token(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != TOKEN_LEN {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| {
        let offset = index % UUID_TEXT_LEN;
        if matches!(offset, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            matches!(*byte, b'0'..=b'9' | b'A'..=b'F')
        }
    })
}

/// One registered menu owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    observation_context: String,
    recording_task_id: Option<String>,
}

impl MenuEntry {
    /// Return the observation context that registered the owner.
    #[must_use]
    pub fn observation_context(&self) -> &str {
        &self.observation_context
    }

    /// Return the recording task id that registered the owner, when present.
    #[must_use]
    pub fn recording_task_id(&self) -> Option<&str> {
        self.recording_task_id.as_deref()
    }
}

/// The per-runtime registry of menu-owner tokens.
///
/// The registry has no time-to-live and no capacity limit.
#[derive(Debug, Default)]
pub struct MenuOwners {
    entries: HashMap<String, MenuEntry>,
}

impl MenuOwners {
    /// Create an empty owner registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mint and register a fresh owner token for `observation_context` and
    /// `recording_task_id`.
    pub fn register(
        &mut self,
        observation_context: &str,
        recording_task_id: Option<&str>,
    ) -> MenuToken {
        let token = MenuToken::mint();
        let entry = MenuEntry {
            observation_context: observation_context.to_owned(),
            recording_task_id: recording_task_id.map(str::to_owned),
        };
        let _ = self.entries.insert(token.as_str().to_owned(), entry);
        token
    }

    /// Resolve `token` for a session with the same context and recording task.
    #[must_use]
    pub fn resolve(
        &self,
        token: &MenuToken,
        observation_context: &str,
        recording_task_id: Option<&str>,
    ) -> Option<&MenuEntry> {
        let entry = self.entries.get(token.as_str())?;
        if entry.observation_context != observation_context {
            return None;
        }
        if entry.recording_task_id.as_deref() != recording_task_id {
            return None;
        }
        Some(entry)
    }

    /// Remove an owned token; an unknown token is a silent no-op.
    pub fn remove_owned(&mut self, token: &str) {
        let _ = self.entries.remove(token);
    }

    /// Release only the session's owned token on logical close.
    ///
    /// A borrowed owner is not released here.
    pub fn release_owned(&mut self, session: &mut Session) {
        if let Some(token) = session.take_owned_menu_owner() {
            self.remove_owned(&token);
        }
    }

    /// Return whether `token` is registered.
    #[must_use]
    pub fn contains(&self, token: &str) -> bool {
        self.entries.contains_key(token)
    }

    /// Return the number of registered owners.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return whether the registry holds no owners.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A thread-safe handle to the server's single menu-owner registry.
#[derive(Debug, Clone, Default)]
pub struct SharedMenuOwners {
    inner: Arc<Mutex<MenuOwners>>,
}

impl SharedMenuOwners {
    /// Create an empty shared owner registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lock the registry, recovering from a poisoned lock.
    pub fn lock(&self) -> MutexGuard<'_, MenuOwners> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Mint and register a fresh owner token.
    pub fn register(
        &self,
        observation_context: &str,
        recording_task_id: Option<&str>,
    ) -> MenuToken {
        self.lock().register(observation_context, recording_task_id)
    }

    /// Return whether `token` resolves for the session context and task.
    #[must_use]
    pub fn resolve(
        &self,
        token: &MenuToken,
        observation_context: &str,
        recording_task_id: Option<&str>,
    ) -> bool {
        self.lock()
            .resolve(token, observation_context, recording_task_id)
            .is_some()
    }

    /// Remove an owned token; an unknown token is a silent no-op.
    pub fn remove_owned(&self, token: &str) {
        self.lock().remove_owned(token);
    }

    /// Return the number of registered owners.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Return whether the registry holds no owners.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

/// Build the exact `finish_cell` precondition refusal.
fn refusal() -> ProtocolError {
    ProtocolError::invalid_request(ERROR_FINISH_CELL)
}

/// Check the `finish_cell` preconditions and record the handoff.
///
/// Return `Ok(ok)` where `ok` is true when the handoff preserves the context
/// menu: `preserve_context_menu` is true and no request was interrupted.
///
/// # Errors
///
/// Return `invalid_request` with the 64-byte [`ERROR_FINISH_CELL`] text when
/// the session has no live open menu owner, a request is in flight, or
/// `preserve_context_menu` is not a boolean.
pub fn finish_cell(
    owners: &MenuOwners,
    session: &mut Session,
    object: &Map<String, Value>,
) -> Result<bool, ProtocolError> {
    let live_and_idle = session.borrowed_menu_owner().is_some_and(|token| {
        !session.pending().input_session().is_closed()
            && owners.contains(token)
            && !session.pending().has_in_flight()
    });
    if !live_and_idle {
        return Err(refusal());
    }
    let preserve = match object.get(PRESERVE_CONTEXT_MENU_KEY) {
        None => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(refusal()),
    };
    session.mark_cell_finished(preserve);
    Ok(preserve && !session.pending().had_interruption())
}

#[cfg(test)]
mod tests;
