// SPDX-License-Identifier: LicenseRef-Proprietary

//! Truncation reason strings and their insertion-ordered set.
//!
//! The four budget reasons come from `TraversalBudget` in
//! `docs/re/notes/ax-build-nodes.md`. The walker tags come from
//! `docs/source-inventory.md` and the pinned 0.7.10 binary disassembly
//! (`node_cap` at the walker node guard and `visit_cap` in `TraversalBudget`).

use std::fmt;

/// Name one truncation reason tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TruncationReason {
    /// The 5 s monotonic traversal deadline expired.
    TimeCap,
    /// The caller cancelled the traversal.
    RequestCancelled,
    /// The menu-layout probe budget expired.
    MenuLayoutProbeBudget,
    /// Accepted attribute text exceeded 2,097,152 UTF-8 bytes.
    ByteCap,
    /// The 12,000-visit budget expired.
    VisitCap,
    /// Traversal reached the depth bound.
    DepthCap,
    /// Traversal reached the 4,000-node bound.
    NodeCap,
    /// Traversal skipped an off-screen element.
    OffscreenFilter,
}

impl TruncationReason {
    /// Every reason in recovered order.
    pub const ALL: [Self; 8] = [
        Self::TimeCap,
        Self::RequestCancelled,
        Self::MenuLayoutProbeBudget,
        Self::ByteCap,
        Self::VisitCap,
        Self::DepthCap,
        Self::NodeCap,
        Self::OffscreenFilter,
    ];

    /// Return the exact protocol string for this reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TimeCap => "time_cap",
            Self::RequestCancelled => "request_cancelled",
            Self::MenuLayoutProbeBudget => "menu_layout_probe_budget",
            Self::ByteCap => "byte_cap",
            Self::VisitCap => "visit_cap",
            Self::DepthCap => "depth_cap",
            Self::NodeCap => "node_cap",
            Self::OffscreenFilter => "offscreen_filter",
        }
    }
}

impl fmt::Display for TruncationReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Hold truncation reasons in first-insertion order without duplicates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TruncationReasons {
    entries: Vec<TruncationReason>,
}

impl TruncationReasons {
    /// Create an empty reason set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Insert one reason and return true when it was new.
    pub fn insert(&mut self, reason: TruncationReason) -> bool {
        if self.entries.contains(&reason) {
            return false;
        }
        self.entries.push(reason);
        true
    }

    /// Return true when `reason` is in the set.
    #[must_use]
    pub fn contains(&self, reason: TruncationReason) -> bool {
        self.entries.contains(&reason)
    }

    /// Return true when the set holds no reason.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Return the number of distinct reasons.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return the reasons in insertion order.
    #[must_use]
    pub fn as_slice(&self) -> &[TruncationReason] {
        &self.entries
    }

    /// Return the protocol strings in insertion order.
    #[must_use]
    pub fn labels(&self) -> Vec<&'static str> {
        self.entries.iter().map(|reason| reason.as_str()).collect()
    }
}

#[cfg(test)]
mod tests;
