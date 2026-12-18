// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `type_text` pre-read, adaptive write, verify ladder and recovery
//! (RE4 RT38).
//!
//! The target field is pre-read for its value, selection, role and
//! placeholder. The write is delegated to the platform host, then verified
//! raw, normalised and placeholder-prefix-stripped. A renderer or non-text-area
//! target gets one AX redelivery, a 1.2 s wait and a re-read. A failed recovery
//! never clears the field or raises the app, and coordinate input that cannot
//! verify adoption skips auto-submit.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::clock::Clock;
use crate::input::verify::{VERIFICATION_SCREENSHOT, unverifiable};
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::type_text::Args;

/// The role that bypasses renderer AX redelivery.
pub const AX_TEXT_AREA_ROLE: &str = "AXTextArea";

/// The backend label for the AX insert delivery path.
pub const USED_BACKEND_AX_INSERT: &str = "ax_insert";

/// The backend label for the screenshot-verified delivery path.
pub const USED_BACKEND_SCREENSHOT: &str = "screenshot";

/// The effect label for a text write whose readback mismatched.
pub const EFFECT_CONTENT_MISMATCH: &str = "content_mismatch";

/// The effect label for a text write that landed on the foreground target.
pub const EFFECT_FOREGROUND_TARGETED: &str = "foreground_targeted";

/// The wait between an AX redelivery and its readback (1.2 s).
pub const REDELIVERY_DELAY: Duration = Duration::from_millis(1200);

/// The diagnosis status for an unverified editor write.
pub const STATUS_DID_NOT_VERIFY: &str = "did not verify";

/// The message for a verified delivery with an unconfirmed caret.
pub const MESSAGE_DELIVERED_VERIFIED: &str = "text delivered and verified; caret position unconfirmed — the next insertion point may differ from the end of the inserted text";

/// The message for an unverified coordinate delivery.
pub const MESSAGE_POSTCONDITION_UNVERIFIED: &str = "action was delivered but its postcondition could not be verified; call get_app_state and inspect";

/// The message when a post-redelivery readback no longer matches exactly.
pub const MESSAGE_REDELIVERED_MISMATCH: &str =
    "redelivered, but the post-write readback no longer matches exactly — verify via get_app_state";

/// The error when an AX recovery attempt fails.
pub const MESSAGE_AX_RECOVERY_FAILED: &str = "AX recovery failed; the field may contain partial input — inspect it with get_app_state before retrying";

/// The error when the renderer requires editing commands instead of AXValue.
pub const MESSAGE_RENDERER_NEEDS_EDITING: &str =
    "renderer editor requires editing commands; AXValue recovery refused";

/// The error when the AX redelivery did not verify the exact value.
pub const MESSAGE_AX_REDELIVERY_FAILED: &str = "AX redelivery did not verify exact value";

/// The message when submit was skipped because no live editor was found.
pub const MESSAGE_SUBMIT_SKIPPED_NO_EDITOR: &str = "text was verified, but submit was skipped because the live editor could not be found; no Return was delivered";

/// The suffix appended when auto-submit is skipped.
pub const SUFFIX_SUBMIT_SKIPPED_REOBSERVE: &str = "; submit skipped, re-observe before retrying";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// Hold one text selection range in the target field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    /// The UTF-16 location of the selection.
    pub location: usize,
    /// The UTF-16 length of the selection.
    pub length: usize,
}

/// Hold the pre-read or readback state of the target field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldSnapshot {
    /// The current `AXValue` text.
    pub value: Option<String>,
    /// The current `AXSelectedTextRange`.
    pub selection: Option<TextRange>,
    /// The target element role.
    pub role: Option<String>,
    /// The target element placeholder text.
    pub placeholder: Option<String>,
}

/// Name one target element for pre-read and readback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeTextTarget {
    /// The snapshot index of the target element.
    pub index: i64,
    /// The target window, when known.
    pub window_id: Option<u32>,
}

/// Hold the decoded and resolved inputs of one `type_text` call.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeTextRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The text to type.
    pub text: String,
    /// The snapshot index of the target element.
    pub index: Option<i64>,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// Whether to press Return after a verified write.
    pub submit: bool,
    /// Whether the caller requested a select-all and delete first.
    pub clear: bool,
    /// Whether the caller requested the foreground path.
    pub activate: bool,
    /// The screenshot pixel x coordinate.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    pub y: Option<f64>,
}

impl TypeTextRequest {
    /// Map the decoded `type_text` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            text: args.text.clone(),
            index: args.index,
            window_id: args.window_id,
            submit: args.submit.unwrap_or(false),
            clear: args.clear.unwrap_or(false),
            activate: args.activate.unwrap_or(false),
            x: args.x,
            y: args.y,
        }
    }

    /// Return true when the target is a screenshot coordinate rather than an index.
    #[must_use]
    pub fn is_coordinate_input(&self) -> bool {
        self.index.is_none() && (self.x.is_some() || self.y.is_some())
    }
}

/// Hold the pre-read state passed to the adaptive write.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteInput {
    /// The request being delivered.
    pub request: TypeTextRequest,
    /// The pre-read field state.
    pub pre_read: FieldSnapshot,
    /// Whether the normalised pre-read value already equals the text.
    pub content_already_present: bool,
}

/// Name the backend that delivered the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsedBackend {
    /// The AX insert delivery backend.
    AxInsert,
    /// The screenshot-verified delivery backend.
    Screenshot,
}

impl UsedBackend {
    /// Return the exact wire backend label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AxInsert => USED_BACKEND_AX_INSERT,
            Self::Screenshot => USED_BACKEND_SCREENSHOT,
        }
    }
}

/// Hold the outcome of the delegated adaptive write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOutcome {
    /// The backend that delivered the text.
    pub used_backend: UsedBackend,
}

/// Hold the request of one AX redelivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxRedeliveryRequest {
    /// The snapshot index of the live editor.
    pub index: i64,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// The expected text.
    pub expected: String,
}

/// Report the outcome of one AX redelivery attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxRedelivery {
    /// The live element accepted the AXValue write.
    Written,
    /// The renderer needs editing commands, so AXValue recovery refused.
    RefusedEditingCommands,
    /// The live editor could not be found.
    LiveEditorMissing,
    /// The AX redelivery did not verify the exact value.
    DidNotVerify,
}

/// Report the outcome of an auto-submit Return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// The Return key was delivered.
    Delivered,
    /// The live editor could not be found, so no Return was delivered.
    LiveEditorMissing,
    /// The Return key delivery failed at the platform seam.
    DeliveryFailed(PlatformError),
}

/// Hold the cancellation poll inputs for one `type_text` call.
pub struct TypeTextControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `type_text` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait TypeTextHost {
    /// Return the frontmost application pid, when known.
    fn frontmost_pid(&self) -> Option<i32>;

    /// Pre-read or re-read the target field state.
    fn read_field(&self, pid: i32, target: &TypeTextTarget) -> FieldSnapshot;

    /// Delegate the adaptive text write.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot deliver the text.
    fn write_text(&self, pid: i32, input: &WriteInput) -> Result<WriteOutcome, PlatformError>;

    /// Attempt one verified AX redelivery of the live editor value.
    fn ax_redeliver(&self, pid: i32, input: &AxRedeliveryRequest) -> AxRedelivery;

    /// Return true when `pid` is a renderer editing family application.
    fn renderer_editing_family(&self, pid: i32) -> bool;

    /// Deliver the auto-submit Return key.
    fn submit(&self, pid: i32) -> SubmitOutcome;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);
}

/// The comparison stage that verified the observed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyStage {
    /// The raw observed text equals the expected text.
    Raw,
    /// The normalised observed text equals the normalised expected text.
    Normalized,
    /// The placeholder prefix was stripped before the comparison matched.
    PlaceholderPrefixStripped,
}

/// Hold the editor-write diagnosis payload.
///
/// The coding keys match the 0.7.10 `EditorWriteDiagnosis` keys; nil optionals
/// are omitted from JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditorWriteDiagnosis {
    /// The receipt id, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt_id: Option<String>,
    /// The diagnosis status.
    pub status: String,
    /// The transformation description, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transformation: Option<String>,
    /// The expected raw text.
    pub expected_utf: String,
    /// The observed raw text.
    pub observed_utf: String,
    /// The expected normalised text.
    pub expected_normalized_utf: String,
    /// The observed normalised text.
    pub observed_normalized_utf: String,
    /// The expected normalised UTF-16 length.
    pub expected_normalized_utf16_count: usize,
    /// The observed normalised UTF-16 length.
    pub observed_normalized_utf16_count: usize,
    /// The first differing normalised UTF-16 unit, when any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_normalized_difference: Option<usize>,
}

/// Normalise text for comparison: canonical line endings and non-breaking space.
///
/// The exact 0.7.10 `normalizeElectronTextValue` body is not decompiled
/// (OPEN-3); this shared implementation canonicalises line endings and maps
/// non-breaking spaces to ASCII spaces.
#[must_use]
pub fn normalize_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\u{00A0}' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// Return the first section that verifies `observed` against `expected`.
///
/// The stages are raw equality, normalised equality and placeholder-prefix
/// stripping, in that order.
#[must_use]
pub fn verify_observed(
    observed: &str,
    expected: &str,
    placeholder: Option<&str>,
) -> Option<VerifyStage> {
    if observed == expected {
        return Some(VerifyStage::Raw);
    }
    if normalize_text(observed) == normalize_text(expected) {
        return Some(VerifyStage::Normalized);
    }
    let placeholder = placeholder.filter(|value| !value.is_empty())?;
    let stripped = observed.strip_prefix(placeholder)?;
    if normalize_text(stripped) == normalize_text(expected) {
        Some(VerifyStage::PlaceholderPrefixStripped)
    } else {
        None
    }
}

/// Verify the observed value of one field snapshot.
#[must_use]
pub fn verify_field(snapshot: &FieldSnapshot, expected: &str) -> Option<VerifyStage> {
    let value = snapshot.value.as_deref()?;
    verify_observed(value, expected, snapshot.placeholder.as_deref())
}

/// Return true when a single-line text is not doubled in `observed`.
#[must_use]
pub fn single_line_unduplicated(observed: &str, expected: &str) -> bool {
    if expected.is_empty() || expected.contains('\n') {
        return true;
    }
    observed.matches(expected).count() <= 1
}

/// Return true when the normalised pre-read value already equals `expected`.
#[must_use]
pub fn content_already_present(snapshot: &FieldSnapshot, expected: &str) -> bool {
    snapshot
        .value
        .as_deref()
        .is_some_and(|value| normalize_text(value) == normalize_text(expected))
}

/// Return the first differing normalised UTF-16 unit, when any.
#[must_use]
pub fn first_normalized_difference(expected: &str, observed: &str) -> Option<usize> {
    let left: Vec<u16> = normalize_text(expected).encode_utf16().collect();
    let right: Vec<u16> = normalize_text(observed).encode_utf16().collect();
    left.iter()
        .zip(right.iter())
        .position(|(left_unit, right_unit)| left_unit != right_unit)
        .or_else(|| (left.len() != right.len()).then_some(left.len().min(right.len())))
}

/// Run the adaptive `type_text` verification ladder.
#[must_use]
pub fn type_text(
    request: &TypeTextRequest,
    host: &dyn TypeTextHost,
    control: &TypeTextControl<'_>,
) -> OkResult {
    if let Some(result) = stopped(control) {
        return result;
    }
    let context = CallContext {
        request,
        host,
        control,
        front_before: host.frontmost_pid(),
    };
    target_delivery(&context)
}

struct CallContext<'a, 'b> {
    request: &'a TypeTextRequest,
    host: &'a dyn TypeTextHost,
    control: &'b TypeTextControl<'b>,
    front_before: Option<i32>,
}

#[derive(Clone, Copy)]
struct DiagnosisFields<'a> {
    expected: &'a str,
    observed: &'a str,
}

fn target_delivery(context: &CallContext<'_, '_>) -> OkResult {
    let Some(index) = context.request.index else {
        return coordinate_delivery(context);
    };
    let target = TypeTextTarget {
        index,
        window_id: context.request.window_id,
    };
    let pre_read = context.host.read_field(context.request.pid, &target);
    let write = WriteInput {
        request: context.request.clone(),
        content_already_present: content_already_present(&pre_read, &context.request.text),
        pre_read: pre_read.clone(),
    };
    let outcome = match context.host.write_text(context.request.pid, &write) {
        Ok(outcome) => outcome,
        Err(error) => return platform_failure(error),
    };
    if let Some(result) = stopped(context.control) {
        return result;
    }
    let observed = context.host.read_field(context.request.pid, &target);
    if verify_field(&observed, &context.request.text).is_some() {
        return finish_verified(context, outcome.used_backend);
    }
    let role = observed.role.as_deref().or(pre_read.role.as_deref());
    let renderer = context.host.renderer_editing_family(context.request.pid);
    let fields = DiagnosisFields {
        expected: &context.request.text,
        observed: observed.value.as_deref().unwrap_or(""),
    };
    if renderer && role != Some(AX_TEXT_AREA_ROLE) {
        return recover_renderer(context, fields);
    }
    unverified_result(
        &fields,
        context.front_before != context.host.frontmost_pid(),
    )
}

fn coordinate_delivery(context: &CallContext<'_, '_>) -> OkResult {
    let write = WriteInput {
        request: context.request.clone(),
        pre_read: FieldSnapshot::default(),
        content_already_present: false,
    };
    match context.host.write_text(context.request.pid, &write) {
        Ok(outcome) => coordinate_result(context, outcome.used_backend),
        Err(error) => platform_failure(error),
    }
}

fn coordinate_result(context: &CallContext<'_, '_>, backend: UsedBackend) -> OkResult {
    let mut result = unverifiable();
    result.used_backend = Some(backend.as_str().to_owned());
    result.foreground_changed = Some(context.front_before != context.host.frontmost_pid());
    result.window_id = context.request.window_id.map(i64::from);
    result.message = Some(if context.request.submit {
        format!("{MESSAGE_POSTCONDITION_UNVERIFIED}{SUFFIX_SUBMIT_SKIPPED_REOBSERVE}")
    } else {
        MESSAGE_POSTCONDITION_UNVERIFIED.to_owned()
    });
    result
}

fn finish_verified(context: &CallContext<'_, '_>, backend: UsedBackend) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(true);
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.used_backend = Some(backend.as_str().to_owned());
    result.effect = Some(EFFECT_FOREGROUND_TARGETED.to_owned());
    result.foreground_changed = Some(context.front_before != context.host.frontmost_pid());
    result.window_id = context.request.window_id.map(i64::from);
    result.message = Some(MESSAGE_DELIVERED_VERIFIED.to_owned());
    if !context.request.submit {
        return result;
    }
    if let Some(stop_result) = stopped(context.control) {
        return stop_result;
    }
    match context.host.submit(context.request.pid) {
        SubmitOutcome::Delivered => result,
        SubmitOutcome::LiveEditorMissing => {
            result.message = Some(MESSAGE_SUBMIT_SKIPPED_NO_EDITOR.to_owned());
            result
        }
        SubmitOutcome::DeliveryFailed(error) => {
            result.ok = false;
            result.error = Some(error.to_string());
            result.message = None;
            result
        }
    }
}

fn recover_renderer(context: &CallContext<'_, '_>, fields: DiagnosisFields<'_>) -> OkResult {
    if let Some(result) = stopped(context.control) {
        return result;
    }
    let redelivery = AxRedeliveryRequest {
        index: context.request.index.unwrap_or_default(),
        window_id: context.request.window_id,
        expected: context.request.text.clone(),
    };
    match context.host.ax_redeliver(context.request.pid, &redelivery) {
        AxRedelivery::Written => redelivery_readback(context),
        AxRedelivery::RefusedEditingCommands => {
            message_failure(MESSAGE_RENDERER_NEEDS_EDITING, fields)
        }
        AxRedelivery::LiveEditorMissing => message_failure(MESSAGE_AX_RECOVERY_FAILED, fields),
        AxRedelivery::DidNotVerify => message_failure(MESSAGE_AX_REDELIVERY_FAILED, fields),
    }
}

fn redelivery_readback(context: &CallContext<'_, '_>) -> OkResult {
    context.host.sleep(REDELIVERY_DELAY);
    let target = TypeTextTarget {
        index: context.request.index.unwrap_or_default(),
        window_id: context.request.window_id,
    };
    let observed = context.host.read_field(context.request.pid, &target);
    let verified = verify_field(&observed, &context.request.text).is_some();
    let deduplicated = observed
        .value
        .as_deref()
        .is_some_and(|value| single_line_unduplicated(value, &context.request.text));
    if verified && deduplicated {
        return finish_verified(context, UsedBackend::Screenshot);
    }
    let fields = DiagnosisFields {
        expected: &context.request.text,
        observed: observed.value.as_deref().unwrap_or(""),
    };
    let mut result = empty_result(false);
    result.message = Some(MESSAGE_REDELIVERED_MISMATCH.to_owned());
    result.used_backend = Some(USED_BACKEND_AX_INSERT.to_owned());
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.effect = Some(EFFECT_CONTENT_MISMATCH.to_owned());
    result.foreground_changed = Some(context.front_before != context.host.frontmost_pid());
    result.editor_write_diagnosis = Some(diagnosis_value(&fields));
    result
}

fn unverified_result(fields: &DiagnosisFields<'_>, foreground_changed: bool) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(STATUS_DID_NOT_VERIFY.to_owned());
    result.effect = Some(EFFECT_CONTENT_MISMATCH.to_owned());
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.foreground_changed = Some(foreground_changed);
    result.editor_write_diagnosis = Some(diagnosis_value(fields));
    result
}

fn message_failure(message: &str, fields: DiagnosisFields<'_>) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(message.to_owned());
    result.effect = Some(EFFECT_CONTENT_MISMATCH.to_owned());
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.editor_write_diagnosis = Some(diagnosis_value(&fields));
    result
}

fn platform_failure(error: PlatformError) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_string());
    result
}

fn stopped(control: &TypeTextControl<'_>) -> Option<OkResult> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    let mut result = empty_result(false);
    result.error = Some(text.to_owned());
    Some(result)
}

fn diagnosis_value(fields: &DiagnosisFields<'_>) -> Value {
    let expected_normalized = normalize_text(fields.expected);
    let observed_normalized = normalize_text(fields.observed);
    let diagnosis = EditorWriteDiagnosis {
        receipt_id: None,
        status: STATUS_DID_NOT_VERIFY.to_owned(),
        transformation: None,
        expected_utf: fields.expected.to_owned(),
        observed_utf: fields.observed.to_owned(),
        expected_normalized_utf16_count: expected_normalized.encode_utf16().count(),
        observed_normalized_utf16_count: observed_normalized.encode_utf16().count(),
        first_normalized_difference: first_normalized_difference(
            &expected_normalized,
            &observed_normalized,
        ),
        expected_normalized_utf: expected_normalized,
        observed_normalized_utf: observed_normalized,
    };
    serde_json::to_value(&diagnosis).unwrap_or(Value::Null)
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
