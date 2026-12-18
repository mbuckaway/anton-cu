// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pending-editor-write safety ladder (RE4 RT36).
//!
//! Mirrors `ServiceIPC.PendingEditorWrites.assess` and `isReplay`. Scope
//! equality includes the launch date and the window, so a relaunched app
//! starts clean. Decision tags are 0 blocked, 1 acknowledged, 2
//! acknowledgedTransformation, 3 acknowledgedUnverified and 4 allow.

use std::collections::HashMap;
use std::fmt;

use uuid::Uuid;

/// The plain-text format selector.
pub const FORMAT_TEXT: &str = "text";

/// Identify one app launch by the 64-bit platform date value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LaunchDate(u64);

impl LaunchDate {
    /// Create a launch date from its 64-bit value.
    #[must_use]
    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    /// Return the 64-bit value.
    #[must_use]
    pub const fn to_bits(self) -> u64 {
        self.0
    }
}

/// Name one editor-write scope: pid, launch date and optional window.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scope {
    /// The target process id.
    pub pid: i32,
    /// The app launch date.
    pub launch_date: LaunchDate,
    /// The target window, when known.
    pub window: Option<String>,
}

/// Describe one editor-write operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// A text edit with its clear flag and wire format.
    Edit {
        /// The requested text.
        text: String,
        /// Whether the edit clears the field first.
        clear: bool,
        /// The payload format selector.
        format: String,
    },
    /// A return-key write.
    ReturnKey,
    /// Another editor write.
    Other,
}

impl Operation {
    fn edit_fields(&self) -> Option<(&str, bool, &str)> {
        match self {
            Self::Edit {
                text,
                clear,
                format,
            } => Some((text.as_str(), *clear, format.as_str())),
            Self::ReturnKey | Self::Other => None,
        }
    }

    fn is_edit(&self) -> bool {
        matches!(self, Self::Edit { .. })
    }

    fn is_plain_text_edit(&self) -> bool {
        matches!(self, Self::Edit { format, .. } if format == FORMAT_TEXT)
    }

    fn requires_formatting_verification(&self) -> bool {
        matches!(self, Self::Edit { format, .. } if format != FORMAT_TEXT)
    }
}

/// Record one earlier unverified edit payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnverifiedWrite {
    /// The requested text.
    pub text: String,
    /// Whether the edit clears the field first.
    pub clear: bool,
    /// The payload format selector.
    pub format: String,
}

impl UnverifiedWrite {
    fn matches(&self, operation: &Operation) -> bool {
        let Some((text, clear, format)) = operation.edit_fields() else {
            return false;
        };
        self.text == text && self.clear == clear && self.format == format
    }
}

/// Record the authorization stored for one editor write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditAuthorization {
    /// A continuation of an unverified edit.
    Continuation(Operation),
    /// A correction after a transformed edit.
    Correction(Operation),
}

/// A closure that checks a pending-entry condition.
pub type Check = Box<dyn Fn() -> bool + Send + Sync>;

/// A closure that checks a continuation target.
pub type TargetCheck = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// Hold one pending editor-write record.
pub struct Entry {
    /// The pending write id.
    pub id: Uuid,
    /// The recorded operation.
    pub operation: Operation,
    /// The expected content at the write, when known.
    pub expected_content: Option<String>,
    /// Whether the write allows replacement confirmation.
    pub allows_replacement_confirmation: bool,
    /// Whether the original effect is confirmed.
    pub reconciled: bool,
    /// Whether the write was transformed.
    pub transformed: bool,
    /// Earlier unverified edit payloads.
    pub earlier_unverified: Vec<UnverifiedWrite>,
    /// Whether the armed continuation still matches.
    pub continuation_matches: Option<Check>,
    /// Whether the continuation preparation still matches.
    pub continuation_preparation_matches: Option<Check>,
    /// The stored edit authorization.
    pub edit_authorization: Option<EditAuthorization>,
    /// Whether the continuation target still matches.
    pub continuation_target_matches: Option<TargetCheck>,
    /// Check whether the original effect is confirmed.
    pub confirms_original_effect: Check,
    /// Check whether the transformed effect is confirmed.
    pub confirms_transformed_effect: Option<Check>,
}

/// Report the `assess` decision (tags 0 to 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Tag 0: blocked by the pending write `id`.
    Blocked(Uuid),
    /// Tag 1: acknowledged, with the formatting-verification flag.
    Acknowledged {
        /// The pending write id.
        id: Uuid,
        /// Whether the caller needs separate formatting verification.
        requires_formatting_verification: bool,
    },
    /// Tag 2: acknowledged after a transformation.
    AcknowledgedTransformation(Uuid),
    /// Tag 3: acknowledged while earlier state is unverified.
    AcknowledgedUnverified(Uuid),
    /// Tag 4: allow the write.
    Allow,
}

impl Decision {
    /// Return the decision tag, 0 to 4.
    #[must_use]
    pub const fn tag(&self) -> u8 {
        match self {
            Self::Blocked(_) => 0,
            Self::Acknowledged { .. } => 1,
            Self::AcknowledgedTransformation(_) => 2,
            Self::AcknowledgedUnverified(_) => 3,
            Self::Allow => 4,
        }
    }

    /// Return the blocking write id, when the decision is `Blocked`.
    #[must_use]
    pub const fn blocked_id(&self) -> Option<Uuid> {
        match self {
            Self::Blocked(id) => Some(*id),
            Self::Acknowledged { .. }
            | Self::AcknowledgedTransformation(_)
            | Self::AcknowledgedUnverified(_)
            | Self::Allow => None,
        }
    }
}

/// Return true when `operation` replays `original`.
///
/// Identical operations replay. Otherwise both must be edits with equal text
/// and format; a clear=false operation replays unconditionally, while
/// clear=true replays only when `expected` equals the text.
#[must_use]
pub fn is_replay(operation: &Operation, original: &Operation, expected: Option<&str>) -> bool {
    if operation == original {
        return true;
    }
    let Some((text, clear, format)) = operation.edit_fields() else {
        return false;
    };
    let Some((original_text, _, original_format)) = original.edit_fields() else {
        return false;
    };
    if text != original_text || format != original_format {
        return false;
    }
    if !clear {
        return true;
    }
    expected == Some(text)
}

/// Hold the inputs of one `assess` call.
#[derive(Debug, Clone, Copy)]
pub struct AssessRequest<'a> {
    /// The target process id.
    pub pid: i32,
    /// The resolved scope, when known.
    pub scope: Option<&'a Scope>,
    /// The operation under assessment.
    pub operation: &'a Operation,
    /// The requested continuation target, when supplied.
    pub requested_target: Option<&'a str>,
}

/// Hold the pending editor writes for one daemon.
#[derive(Default)]
pub struct PendingEditorWrites {
    entries: HashMap<Scope, Entry>,
}

impl fmt::Debug for PendingEditorWrites {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PendingEditorWrites")
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl PendingEditorWrites {
    /// Create an empty pending-write table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Store one pending write under `scope`.
    pub fn insert(&mut self, scope: Scope, entry: Entry) {
        self.entries.insert(scope, entry);
    }

    /// Borrow the stored entry for `scope`.
    #[must_use]
    pub fn entry(&self, scope: &Scope) -> Option<&Entry> {
        self.entries.get(scope)
    }

    /// Record one delivered but unverified editor write under `scope`.
    ///
    /// The recorded effect stays unconfirmed until a later observation
    /// reconciles it, so a repeat or a conflicting write is blocked.
    pub fn record_unverified(&mut self, scope: Scope, operation: Operation) -> Uuid {
        let id = Uuid::new_v4();
        let entry = Entry {
            id,
            operation,
            expected_content: None,
            allows_replacement_confirmation: false,
            reconciled: false,
            transformed: false,
            earlier_unverified: Vec::new(),
            continuation_matches: None,
            continuation_preparation_matches: None,
            edit_authorization: None,
            continuation_target_matches: None,
            confirms_original_effect: Box::new(|| false),
            confirms_transformed_effect: None,
        };
        self.entries.insert(scope, entry);
        id
    }

    /// Return true when any pending write applies to `pid`.
    ///
    /// A present `window` matches its own scope or a window-less scope.
    #[must_use]
    pub fn has_pending(&self, pid: i32, window: Option<&str>) -> bool {
        self.entries.iter().any(|(scope, _)| {
            scope.pid == pid
                && match (scope.window.as_deref(), window) {
                    (_, None) => true,
                    (None, Some(_)) => true,
                    (Some(left), Some(right)) => left == right,
                }
        })
    }

    /// Assess one editor write against the pending-write table.
    ///
    /// The record is removed from the map while the caller closures run, so a
    /// closure never observes a mutable borrow. The record is written back
    /// before every decision except the reconciled non-replay allow, which
    /// removes it.
    pub fn assess<F>(&mut self, request: &AssessRequest<'_>, replacement_confirms: F) -> Decision
    where
        F: Fn(&Entry) -> bool,
    {
        let Some(scope) = request.scope else {
            return self.assess_without_scope(request.pid);
        };
        let Some(mut entry) = self.entries.remove(scope) else {
            return Decision::Allow;
        };
        entry.edit_authorization = None;
        let mut replayed = is_replay(
            request.operation,
            &entry.operation,
            entry.expected_content.as_deref(),
        );
        if !replayed {
            replayed = entry
                .earlier_unverified
                .iter()
                .any(|write| write.matches(request.operation));
        }
        if entry.earlier_unverified.is_empty()
            && entry.continuation_matches.is_some()
            && (entry.confirms_original_effect)()
        {
            entry.continuation_matches = None;
            entry.continuation_preparation_matches = None;
            entry.reconciled = true;
        }
        let plain = entry.continuation_matches.is_none() && entry.earlier_unverified.is_empty();
        let (decision, keep) = if plain {
            let context = PlainContext {
                operation: request.operation,
                replayed,
                replacement_confirms: &replacement_confirms,
            };
            decide_plain(&mut entry, &context)
        } else {
            let context = ContinuationContext {
                operation: request.operation,
                replayed,
                requested_target: request.requested_target,
            };
            (decide_continuation(&mut entry, &context), true)
        };
        if keep {
            self.entries.insert(scope.clone(), entry);
        }
        decision
    }

    fn assess_without_scope(&self, pid: i32) -> Decision {
        self.entries
            .iter()
            .find(|(scope, _)| scope.pid == pid)
            .map_or(Decision::Allow, |(_, entry)| Decision::Blocked(entry.id))
    }
}

impl PendingEditorWrites {
    /// Return true when the table holds no pending write.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

struct PlainContext<'a, F> {
    operation: &'a Operation,
    replayed: bool,
    replacement_confirms: &'a F,
}

struct ContinuationContext<'a> {
    operation: &'a Operation,
    replayed: bool,
    requested_target: Option<&'a str>,
}

fn decide_plain<F>(entry: &mut Entry, context: &PlainContext<'_, F>) -> (Decision, bool)
where
    F: Fn(&Entry) -> bool,
{
    if entry.reconciled || (entry.confirms_original_effect)() {
        entry.reconciled = true;
        if context.replayed {
            return (acknowledged(entry.id, context.operation), true);
        }
        return (Decision::Allow, false);
    }
    if entry.transformed
        || entry
            .confirms_transformed_effect
            .as_ref()
            .is_some_and(|check| check())
    {
        entry.transformed = true;
        if context.replayed {
            return (Decision::AcknowledgedTransformation(entry.id), true);
        }
        if !context.operation.is_edit() {
            return (Decision::Blocked(entry.id), true);
        }
        entry.edit_authorization = Some(EditAuthorization::Correction(context.operation.clone()));
        return (Decision::Allow, true);
    }
    let replace = context.replayed
        && entry.allows_replacement_confirmation
        && (!context.operation.is_edit() || context.operation.is_plain_text_edit())
        && (context.replacement_confirms)(entry);
    if replace {
        entry.reconciled = true;
        return (acknowledged(entry.id, context.operation), true);
    }
    (Decision::Blocked(entry.id), true)
}

fn decide_continuation(entry: &mut Entry, context: &ContinuationContext<'_>) -> Decision {
    if context.replayed {
        return Decision::AcknowledgedUnverified(entry.id);
    }
    if !context.operation.is_plain_text_edit() {
        return Decision::Blocked(entry.id);
    }
    let ok = match context.requested_target {
        None => entry
            .continuation_matches
            .as_ref()
            .is_some_and(|check| check()),
        Some(target) => {
            entry
                .continuation_target_matches
                .as_ref()
                .is_some_and(|check| check(target))
                && entry
                    .continuation_matches
                    .as_ref()
                    .is_some_and(|check| check())
        }
    };
    if !ok {
        return Decision::Blocked(entry.id);
    }
    entry.edit_authorization = Some(EditAuthorization::Continuation(context.operation.clone()));
    Decision::Allow
}

fn acknowledged(id: Uuid, operation: &Operation) -> Decision {
    Decision::Acknowledged {
        id,
        requires_formatting_verification: operation.requires_formatting_verification(),
    }
}

#[cfg(test)]
mod tests;
