// SPDX-License-Identifier: LicenseRef-Proprietary

//! The accessibility traversal budget and capture bounds.

pub mod attrs;
pub mod chromium;
pub mod conformance;
pub(crate) mod live;
pub mod read;
pub(crate) mod traverse;

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::observation::bounds::CaptureBounds;
pub use cu_core::observation::bounds::MAX_DEPTH;
use cu_core::observation::truncation::{TruncationReason, TruncationReasons};
use cu_core::platform::NodeAttrs;

/// The menu-layout probe time window.
///
/// The 0.7.10 binary seeds a probe count of 120 but never decrements it, so
/// the count gate is always true and only the time window is observable.
const MENU_PROBE_WINDOW: Duration = Duration::from_secs(1);

/// Select whether traversal enforces the deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraversalMode {
    /// Standard traversal: skip the deadline check.
    Standard,
    /// Raw traversal: enforce the 5 s deadline.
    Raw,
}

/// Hold the per-snapshot traversal budget.
pub struct TraversalBudget<'a> {
    clock: &'a dyn Clock,
    cancelled: &'a dyn Fn() -> bool,
    mode: TraversalMode,
    bounds: CaptureBounds,
    deadline: Duration,
    nodes: usize,
    text_bytes: usize,
    cap_reported: bool,
    menu_deadline: Duration,
    menu_deadline_needs_arming: bool,
}

impl std::fmt::Debug for TraversalBudget<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TraversalBudget")
            .field("mode", &self.mode)
            .field("bounds", &self.bounds)
            .field("deadline", &self.deadline)
            .field("nodes", &self.nodes)
            .field("text_bytes", &self.text_bytes)
            .field("cap_reported", &self.cap_reported)
            .field("menu_deadline", &self.menu_deadline)
            .field(
                "menu_deadline_needs_arming",
                &self.menu_deadline_needs_arming,
            )
            .finish_non_exhaustive()
    }
}

impl<'a> TraversalBudget<'a> {
    /// Create a budget from the injected monotonic clock and cancellation callback.
    ///
    /// The constructor reads the clock once and sets the 5 s deadline.
    #[must_use]
    pub fn new(clock: &'a dyn Clock, mode: TraversalMode, cancelled: &'a dyn Fn() -> bool) -> Self {
        let bounds = CaptureBounds::DEFAULT;
        let now = clock.now();
        Self {
            clock,
            cancelled,
            mode,
            bounds,
            deadline: now.saturating_add(bounds.deadline),
            nodes: 0,
            text_bytes: 0,
            cap_reported: false,
            menu_deadline: Duration::ZERO,
            menu_deadline_needs_arming: true,
        }
    }

    /// Return the monotonic deadline.
    #[must_use]
    pub const fn deadline(&self) -> Duration {
        self.deadline
    }

    /// Return the number of accepted nodes.
    #[must_use]
    pub const fn node_count(&self) -> usize {
        self.nodes
    }

    /// Return the capture bounds in use.
    #[must_use]
    pub const fn bounds(&self) -> CaptureBounds {
        self.bounds
    }

    /// Poll cancellation, mode and deadline in that order for one node.
    pub fn can_continue(&mut self, reasons: &mut TruncationReasons) -> bool {
        if (self.cancelled)() {
            reasons.insert(TruncationReason::RequestCancelled);
            return false;
        }
        if self.mode != TraversalMode::Raw {
            return true;
        }
        if self.cap_reported {
            return false;
        }
        if self.clock.now() < self.deadline {
            return true;
        }
        self.cap_reported = true;
        reasons.insert(TruncationReason::TimeCap);
        false
    }

    /// Accept one node within the node bound.
    pub fn visit(&mut self, reasons: &mut TruncationReasons) -> bool {
        if !self.can_continue(reasons) {
            return false;
        }
        if !self.bounds.node_allowed(self.nodes) {
            reasons.insert(TruncationReason::NodeCap);
            return false;
        }
        self.nodes += 1;
        true
    }

    /// Accept one node's attribute text within the byte bound.
    ///
    /// Standard traversal enforces the 2 MiB byte bound and polls
    /// cancellation; only the 5 s deadline stays raw-only (RT18).
    pub fn accept(&mut self, attrs: &NodeAttrs, reasons: &mut TruncationReasons) -> bool {
        if !self.can_continue(reasons) {
            return false;
        }
        let Some(total) = attribute_text_bytes(attrs, self.text_bytes) else {
            return self.report_byte_cap(reasons);
        };
        if !self.bounds.bytes_allowed(total) {
            return self.report_byte_cap(reasons);
        }
        self.text_bytes = total;
        true
    }

    /// Check the menu-layout probe time window.
    pub fn can_probe_menu(&mut self, reasons: &mut TruncationReasons) -> bool {
        if self.menu_deadline_needs_arming {
            self.menu_deadline = self.clock.now().saturating_add(MENU_PROBE_WINDOW);
            self.menu_deadline_needs_arming = false;
        }
        if !self.can_continue(reasons) {
            return false;
        }
        if self.clock.now() >= self.menu_deadline {
            reasons.insert(TruncationReason::MenuLayoutProbeBudget);
            return false;
        }
        true
    }

    /// Check one traversal depth against the depth bound.
    pub fn check_depth(&self, depth: usize, reasons: &mut TruncationReasons) -> bool {
        if self.bounds.depth_allowed(depth) {
            return true;
        }
        reasons.insert(TruncationReason::DepthCap);
        false
    }

    fn report_byte_cap(&mut self, reasons: &mut TruncationReasons) -> bool {
        self.cap_reported = true;
        reasons.insert(TruncationReason::ByteCap);
        false
    }
}

fn attribute_text_bytes(attrs: &NodeAttrs, base: usize) -> Option<usize> {
    let strings = [
        attrs.role.as_deref(),
        attrs.subrole.as_deref(),
        attrs.title.as_deref(),
        attrs.value.as_deref(),
        attrs.description.as_deref(),
        attrs.help.as_deref(),
        attrs.url.as_deref(),
        attrs.identifier.as_deref(),
    ];
    strings
        .into_iter()
        .flatten()
        .chain(attrs.actions.iter().map(String::as_str))
        .try_fold(base, |total, text| total.checked_add(text.len()))
}

#[cfg(test)]
mod tests;
