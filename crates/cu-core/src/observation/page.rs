// SPDX-License-Identifier: LicenseRef-Proprietary

//! The 60-second AX page lease and paging validation.
//!
//! The lease model mirrors `docs/re/notes/snapshot-read-page.md`: pid, id,
//! filter, bundle, app selector and the monotonic start time. The 80-byte lease
//! is zeroed on expiry, and the store entry has no TTL of its own. `read_page`
//! validates in the recovered eight-step order so the first failing step
//! determines the error.

use std::fmt;

use crate::observation::snapshot::Entry;
use crate::observation::snapshot::store::ObservedSnapshotStore;
use crate::tools::get_app_state::{
    Args as GetAppStateArgs, LIMIT_DEFAULT, LIMIT_MAX, LIMIT_MIN, Mode, OFFSET_MAX, OFFSET_MIN,
};

/// The page-lease lifetime in monotonic seconds.
pub const PAGE_LEASE_TTL_SECONDS: f64 = 60.0;

/// Hold the 80-byte AX page lease.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageLease {
    /// The target process id.
    pub pid: i32,
    /// The snapshot id bound to the page.
    pub id: String,
    /// The `ax_filter` the page was built with.
    pub filter: String,
    /// The app bundle id.
    pub bundle: String,
    /// The original app selector, when present.
    pub app_selector: Option<String>,
    /// The monotonic uptime in seconds at lease start.
    pub started_at: f64,
}

impl PageLease {
    /// Return true when the lease id is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    /// Return true when `now` is inside the valid `0.0 <= age < 60.0` window.
    #[must_use]
    pub fn is_active(&self, now: f64) -> bool {
        (0.0..PAGE_LEASE_TTL_SECONDS).contains(&(now - self.started_at))
    }

    /// Zero every lease field, so the next read fails as stale.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Report one byte-exact `readPage` failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageError {
    /// The lease id, pid, snapshot id or entry id is stale or foreign.
    Stale,
    /// The 60-second lease expired; the lease is now zeroed.
    Expired,
    /// The page belongs to another primary window.
    OtherWindow,
    /// The `ax_filter` differs from the saved page filter.
    FilterDiffers,
    /// The offset is negative or beyond the saved node count.
    OffsetExceeds,
    /// The page belongs to another app selector.
    AppSelector,
}

impl PageError {
    /// Return the exact protocol failure string.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Stale => {
                "paginated snapshot_id is stale or belongs to another app/context; start a new AX page"
            }
            Self::Expired => "AX pages expired after 60 seconds; start a new AX page",
            Self::OtherWindow => {
                "AX page belongs to another window; start a new AX page for that window"
            }
            Self::FilterDiffers => {
                "ax_filter differs from the saved AX page; repeat the original filter or start a new page"
            }
            Self::OffsetExceeds => "offset exceeds the saved node_count",
            Self::AppSelector => {
                "AX page belongs to another app selector; repeat the original app or use the returned pid"
            }
        }
    }
}

impl fmt::Display for PageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for PageError {}

/// Report one invalid AX pagination argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageArgError {
    /// `snapshot_id` is present but empty.
    EmptySnapshotId,
    /// The offset is outside `0..=4000`.
    OffsetOutOfRange,
    /// The limit is outside `1..=1000`.
    LimitOutOfRange,
    /// A nonzero offset lacks a saved snapshot id.
    OffsetRequiresSnapshotId,
    /// Pagination requires `mode=ax`.
    ModeNotAx,
    /// Pagination requires an explicit app or pid.
    MissingTarget,
}

impl PageArgError {
    /// Return the exact protocol failure string.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::EmptySnapshotId => "snapshot_id must be a non-empty string",
            Self::OffsetOutOfRange => "offset must be between 0 and 4000",
            Self::LimitOutOfRange => "limit must be between 1 and 1000",
            Self::OffsetRequiresSnapshotId => {
                "nonzero offset requires the paginated snapshot_id; start with offset=0"
            }
            Self::ModeNotAx => "AX pagination requires mode=ax",
            Self::MissingTarget => "AX pagination requires an explicit app or pid",
        }
    }
}

impl fmt::Display for PageArgError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for PageArgError {}

/// Hold the read-page request fields.
#[derive(Debug, Clone, Copy)]
pub struct PageReadContext<'a> {
    /// The caller-resolved pid, when known.
    pub pid: Option<i32>,
    /// The decoded tool arguments.
    pub args: &'a GetAppStateArgs,
    /// The monotonic uptime in seconds.
    pub now: f64,
}

/// Hold one successful page read.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The stored entry copy.
    pub entry: Entry,
    /// The bundle id saved in the lease.
    pub bundle: String,
}

/// Validate the AX pagination arguments.
///
/// # Errors
///
/// Return [`PageArgError`] for the first failed pagination rule.
pub fn validate_page_args(args: &GetAppStateArgs) -> Result<(), PageArgError> {
    if let Some(snapshot_id) = args.snapshot_id.as_deref() {
        if snapshot_id.is_empty() {
            return Err(PageArgError::EmptySnapshotId);
        }
    }
    let offset = args.offset.unwrap_or(OFFSET_MIN);
    if !(OFFSET_MIN..=OFFSET_MAX).contains(&offset) {
        return Err(PageArgError::OffsetOutOfRange);
    }
    if !(LIMIT_MIN..=LIMIT_MAX).contains(&args.limit) {
        return Err(PageArgError::LimitOutOfRange);
    }
    if offset > OFFSET_MIN && args.snapshot_id.is_none() {
        return Err(PageArgError::OffsetRequiresSnapshotId);
    }
    let pagination =
        args.offset.is_some() || args.snapshot_id.is_some() || args.limit != LIMIT_DEFAULT;
    if !pagination {
        return Ok(());
    }
    if args.mode != Mode::Ax {
        return Err(PageArgError::ModeNotAx);
    }
    let has_app = args
        .app
        .as_deref()
        .is_some_and(|app| !app.trim().is_empty());
    if !has_app && args.pid.is_none() {
        return Err(PageArgError::MissingTarget);
    }
    Ok(())
}

/// Read and validate the saved AX page for `lease`.
///
/// On expiry this function zeroes `lease` before returning
/// [`PageError::Expired`].
///
/// # Errors
///
/// Return [`PageError`] for the first failed validation step in the recovered
/// order: lease id, pid, snapshot id, entry id, app selector, TTL, window
/// binding, `ax_filter` and offset bound.
pub fn read_page(
    store: &ObservedSnapshotStore,
    lease: &mut PageLease,
    context: PageReadContext<'_>,
) -> Result<Page, PageError> {
    if lease.is_empty() {
        return Err(PageError::Stale);
    }
    if let Some(pid) = context.pid {
        if pid != lease.pid {
            return Err(PageError::Stale);
        }
    }
    let Some(snapshot_id) = context.args.snapshot_id.as_deref() else {
        return Err(PageError::Stale);
    };
    if snapshot_id != lease.id {
        return Err(PageError::Stale);
    }
    let Some(entry) = store.entry_ref(lease.pid) else {
        return Err(PageError::Stale);
    };
    if entry.id.as_deref() != Some(lease.id.as_str()) {
        return Err(PageError::Stale);
    }
    check_app_selector(lease, context.args.app.as_deref())?;
    if !lease.is_active(context.now) {
        lease.clear();
        return Err(PageError::Expired);
    }
    if let Some(window_id) = context.args.window_id {
        if entry.snapshot.primary_window_id != Some(window_id) {
            return Err(PageError::OtherWindow);
        }
    }
    if context.args.ax_filter.as_deref().unwrap_or("").trim() != lease.filter {
        return Err(PageError::FilterDiffers);
    }
    if let Some(offset) = context.args.offset {
        let node_count = i64::try_from(entry.snapshot.nodes.len()).unwrap_or(i64::MAX);
        if offset < 0 || offset > node_count {
            return Err(PageError::OffsetExceeds);
        }
    }
    let bundle = lease.bundle.clone();
    Ok(Page {
        entry: entry.clone(),
        bundle,
    })
}

fn check_app_selector(lease: &PageLease, app: Option<&str>) -> Result<(), PageError> {
    let Some(app) = app else {
        return Ok(());
    };
    if app.is_empty() {
        return Ok(());
    }
    let trimmed = app.trim();
    let bundle_matches = trimmed == lease.bundle;
    let selector_matches = lease.app_selector.as_deref() == Some(trimmed);
    if bundle_matches || selector_matches {
        return Ok(());
    }
    Err(PageError::AppSelector)
}

#[cfg(test)]
mod tests;
