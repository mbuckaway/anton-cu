// SPDX-License-Identifier: LicenseRef-Proprietary

//! The captured accessibility snapshot model and its recovered layout facts.
//!
//! The model is memory-only and platform-neutral. The layout constants mirror
//! `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`: `AxSnapshot.nodes`
//! sits at `+0x50` (not `+0xa0`), `NodeAttrs` is `0xa0` bytes, `Entry` is
//! `0x98` bytes, and the 80-byte page lease is a separate observation-state
//! field.

use std::time::Duration;

use crate::observation::truncation::TruncationReasons;
use crate::platform::NodeRef;

/// The recovered size of `AXTree.AxSnapshot`.
pub const AX_SNAPSHOT_SIZE: usize = 0x78;

/// The recovered offset of `AxSnapshot.nodes`.
pub const NODES_OFFSET: usize = 0x50;

/// The recovered size of `NodeAttrs`.
pub const NODE_ATTRS_SIZE: usize = 0xA0;

/// The recovered size of `ObservedSnapshotStore.Entry`.
pub const ENTRY_SIZE: usize = 0x98;

/// The recovered stride of `AxNode`.
pub const AX_NODE_STRIDE: usize = 0xC0;

/// The recovered offset of `ObservedSnapshotStore.actionTarget`.
pub const ACTION_TARGET_OFFSET: usize = 0x10;

/// The recovered offset of the observation state's separate `pageLease`.
pub const PAGE_LEASE_OFFSET: usize = 0xA0;

/// The recovered size of `PageLease`.
pub const PAGE_LEASE_SIZE: usize = 0x50;

/// Hold a rectangle in screen points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bounds {
    /// Horizontal origin.
    pub x: f64,
    /// Vertical origin.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Hold the pixel dimensions of an attached screenshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScreenshotDimensions {
    /// Screenshot width in pixels.
    pub width: u32,
    /// Screenshot height in pixels.
    pub height: u32,
}

/// Hold the active-surface metadata rendered in the app-state header block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveSurfaceMetadata {
    /// The active surface kind, such as `AXWindow`.
    pub kind: String,
    /// The active surface title, when present.
    pub title: Option<String>,
    /// The parent window id, when present.
    pub parent_window_id: Option<u32>,
    /// Whether the active surface is modal.
    pub is_modal: bool,
}

/// Name the role of one captured window record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRole {
    /// The primary window of the snapshot target.
    Primary,
    /// A main window that is not the primary target.
    Main,
    /// Any other window record.
    Other,
}

impl WindowRole {
    /// Return the exact renderer label for this role.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Main => "main",
            Self::Other => "other",
        }
    }
}

/// Hold one captured window record.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    /// The window-server id.
    pub window_id: u32,
    /// The window title; an empty string renders as `(untitled)`.
    pub title: String,
    /// The role label.
    pub role: WindowRole,
    /// The screen-point frame, when the record carries one.
    pub frame: Option<Bounds>,
}

/// Hold one rendered accessibility node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxNode {
    /// The node index handed to `on_node_line` and tool targeting.
    pub index: i64,
    /// The zero-based tree depth.
    pub depth: usize,
    /// The unescaped node description line.
    pub description: String,
}

/// Hold one captured accessibility snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AxSnapshot {
    /// The target process id.
    pub pid: i32,
    /// The target application identifier.
    pub app: String,
    /// The root node index.
    pub root_idx: usize,
    /// The captured node count.
    pub node_count: usize,
    /// Whether capture or filtering truncated the tree.
    pub truncated: bool,
    /// The lossy truncation reasons in insertion order.
    pub truncation_reasons: TruncationReasons,
    /// The rendered nodes at `+0x50`.
    pub nodes: Vec<AxNode>,
    /// The window records at `+0x58`.
    pub windows: Vec<WindowInfo>,
    /// The primary window id at `+0x60`, when present.
    pub primary_window_id: Option<u32>,
    /// The accessibility host window id at `+0x68`, when present.
    pub ax_host_window_id: Option<u32>,
    /// The platform element handles at `+0x70`.
    pub elements: Vec<NodeRef>,
    /// Whether the app is Electron-like.
    pub is_electron: bool,
    /// Whether the app is CEF-like.
    pub has_cef: bool,
    /// The element count reported by the snapshot metadata.
    pub element_count: usize,
    /// The active-surface metadata block.
    pub active_surface: ActiveSurfaceMetadata,
    /// The captured screen-point bounds, when present.
    pub captured_bounds: Option<Bounds>,
    /// The screenshot dimensions, when an image is attached.
    pub screenshot: Option<ScreenshotDimensions>,
}

/// Hold the pinned action target for one observed pid.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionTarget {
    /// The target process id.
    pub pid: i32,
    /// The snapshot id that the action was bound to.
    pub observed_id: Option<String>,
    /// The pinned snapshot captured for the action target.
    pub snapshot: AxSnapshot,
}

/// Hold one stored snapshot entry for a pid.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The latest captured snapshot.
    pub snapshot: AxSnapshot,
    /// The capture time on the injected monotonic clock.
    pub captured_at: Duration,
    /// The UUID snapshot id minted by publish.
    pub id: Option<String>,
}

pub mod store;

#[cfg(test)]
mod tests;
