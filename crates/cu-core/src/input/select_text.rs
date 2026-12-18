// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `select_text` semantics (RE4 RT42).
//!
//! The target index must exist in the cached snapshot. `text` wins over a
//! supplied range; range mode requires both `start` and `length` and sets
//! `AXSelectedTextRange`. The selected string returned by the match path is
//! discarded: success is only `{ok:true}`. `snapshot_id` is decoded into the
//! request and never read.

use std::time::Duration;

use crate::clock::Clock;
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::select_text::{Args, Selection};

/// The exact refusal when neither `text` nor a complete range is supplied.
pub const ERROR_SELECT_TEXT_ARGS: &str = "select_text needs {text} or {start,length}";

/// The exact fallback when no cached snapshot exists for the pid.
pub const ERROR_NO_CACHED_SNAPSHOT: &str = "no cached snapshot \u{2014} call get_app_state first";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The `recordAction` kind for `select_text`.
pub const RECORD_ACTION_KIND: u8 = 10;

/// Hold the opaque handle of an accessibility element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// Hold the text-match selection inputs passed to the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectTextSelection {
    /// The text to select.
    pub text: String,
    /// The text before the match used to disambiguate.
    pub prefix: Option<String>,
    /// The text after the match used to disambiguate.
    pub suffix: Option<String>,
    /// The selection style.
    pub selection: Selection,
}

/// Hold the decoded inputs of one `select_text` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectTextRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The snapshot index of the target element.
    pub index: i64,
    /// The text to select.
    pub text: Option<String>,
    /// The selection start offset.
    pub start: Option<i64>,
    /// The selection length.
    pub length: Option<i64>,
    /// The text before the match used to disambiguate.
    pub prefix: Option<String>,
    /// The text after the match used to disambiguate.
    pub suffix: Option<String>,
    /// The selection style.
    pub selection: Selection,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// The decoded snapshot id; never read by the handler.
    pub snapshot_id: Option<String>,
}

impl SelectTextRequest {
    /// Map the decoded `select_text` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            index: args.index,
            text: args.text.clone(),
            start: args.start,
            length: args.length,
            prefix: args.prefix.clone(),
            suffix: args.suffix.clone(),
            selection: args.selection,
            window_id: args.window_id,
            snapshot_id: args.snapshot_id.clone(),
        }
    }
}

/// Report the cached-node lookup result before element resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CachedNodeLookup {
    /// The index exists in the cached snapshot.
    Present,
    /// The index is not in the cached snapshot.
    IndexError(String),
    /// No cached snapshot exists for the pid.
    MissingSnapshot,
}

/// Hold the cancellation poll inputs for one `select_text` call.
pub struct SelectTextControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `select_text` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait SelectTextHost {
    /// Look up `index` in the cached snapshot for `pid`.
    fn cached_node(&self, pid: i32, index: i64) -> CachedNodeLookup;

    /// Return the snapshot-cached element handle for `index`, when present.
    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;

    /// Resolve the element at `index` from the live accessibility tree.
    ///
    /// # Errors
    ///
    /// Return the snapshot error description when resolution fails.
    fn resolve_element(&self, pid: i32, index: i64) -> Result<ElementHandle, String>;

    /// Record one action marker of `kind`.
    fn record_action(&self, pid: i32, index: i64, kind: u8);

    /// Select the text match on `element`; the returned string is discarded.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the accessibility action fails.
    fn ax_select_text(
        &self,
        pid: i32,
        element: ElementHandle,
        selection: &SelectTextSelection,
    ) -> Result<String, PlatformError>;

    /// Set `AXSelectedTextRange` on `element`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the accessibility attribute write fails.
    fn ax_set_selected_text_range(
        &self,
        pid: i32,
        element: ElementHandle,
        start: i64,
        length: i64,
    ) -> Result<(), PlatformError>;
}

/// Run one `select_text` request through the injected host.
#[must_use]
pub fn select_text(
    request: &SelectTextRequest,
    host: &dyn SelectTextHost,
    control: &SelectTextControl<'_>,
) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    match host.cached_node(request.pid, request.index) {
        CachedNodeLookup::Present => {}
        CachedNodeLookup::IndexError(message) => return failure_result(&message),
        CachedNodeLookup::MissingSnapshot => return failure_result(ERROR_NO_CACHED_SNAPSHOT),
    }
    let element = match host.cached_element(request.pid, request.index) {
        Some(element) => element,
        None => match host.resolve_element(request.pid, request.index) {
            Ok(element) => element,
            Err(message) => return failure_result(&message),
        },
    };
    host.record_action(request.pid, request.index, RECORD_ACTION_KIND);
    if let Some(result) = stop_result(control) {
        return result;
    }
    if let Some(text) = request.text.as_deref() {
        let selection = SelectTextSelection {
            text: text.to_owned(),
            prefix: request.prefix.clone(),
            suffix: request.suffix.clone(),
            selection: request.selection,
        };
        return match host.ax_select_text(request.pid, element, &selection) {
            Ok(_selected) => ok_result(),
            Err(error) => failure_result(&error.to_string()),
        };
    }
    match (request.start, request.length) {
        (Some(start), Some(length)) => {
            match host.ax_set_selected_text_range(request.pid, element, start, length) {
                Ok(()) => ok_result(),
                Err(error) => failure_result(&error.to_string()),
            }
        }
        _ => failure_result(ERROR_SELECT_TEXT_ARGS),
    }
}

fn ok_result() -> OkResult {
    empty_result(true)
}

fn failure_result(error: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_owned());
    result
}

fn stop_result(control: &SelectTextControl<'_>) -> Option<OkResult> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    Some(failure_result(text))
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

#[cfg(test)]
mod tests;
