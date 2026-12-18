// SPDX-License-Identifier: LicenseRef-Proprietary

//! The burst-context decision ladder (RE4 RT47).
//!
//! The decision is a pure function over the injected clock. The source
//! `BurstContextPolicy.decide` short-circuits verify-after before inspecting
//! the cache, so a verify-after miss never invalidates the cached context.
//! Tags 0-8 follow the source: disabled, noContext, expired, verifyAfter,
//! keyChanged, anchorInvalidated, frameChanged, windowGone and reuse.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::platform::WindowBounds;

/// The default burst-context TTL in milliseconds.
pub const DEFAULT_TTL_MILLISECONDS: i64 = 2000;

/// The target TTL environment key.
pub const TTL_ENV: &str = "ANTON_CU_BURST_CONTEXT_MS";

/// The 0.7.10 provenance environment key; the target never reads it.
pub const TTL_PROVENANCE_ENV: &str = "KIMI_CU_BURST_CONTEXT_MS";

/// The frame comparison epsilon in points.
pub const FRAME_EPSILON: f64 = 2.0;

/// The invalidation bitmask `1 << tag & 0xF4`.
pub const INVALIDATE_MASK: u16 = 0xF4;

/// The skip bitmask `1 << tag & 0xB`.
pub const SKIP_MASK: u16 = 0xB;

/// One burst-reuse decision tag, 0 through 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstDecision {
    /// Tag 0: reuse is disabled (`ttl < 1`).
    Disabled,
    /// Tag 1: no cached context.
    NoContext,
    /// Tag 2: elapsed time reached the TTL.
    Expired,
    /// Tag 3: verify-after short-circuit.
    VerifyAfter,
    /// Tag 4: pid, window or observation context changed.
    KeyChanged,
    /// Tag 5: the anchor generation changed.
    AnchorInvalidated,
    /// Tag 6: the live frame moved beyond epsilon.
    FrameChanged,
    /// Tag 7: the window is gone with a non-zero probe rect.
    WindowGone,
    /// Tag 8: reuse the cached context.
    Reuse,
}

impl BurstDecision {
    /// Return the source tag 0..=8.
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::NoContext => 1,
            Self::Expired => 2,
            Self::VerifyAfter => 3,
            Self::KeyChanged => 4,
            Self::AnchorInvalidated => 5,
            Self::FrameChanged => 6,
            Self::WindowGone => 7,
            Self::Reuse => 8,
        }
    }

    /// Return true when the tag is in the invalidate mask.
    #[must_use]
    pub const fn invalidates(self) -> bool {
        (1_u16 << self.tag()) & INVALIDATE_MASK != 0
    }

    /// Return true when the tag is in the skip mask.
    #[must_use]
    pub const fn is_skipped(self) -> bool {
        (1_u16 << self.tag()) & SKIP_MASK != 0
    }
}

/// Hold the key of a burst context.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BurstContextKey {
    /// The target process id.
    pub pid: i32,
    /// The target window id.
    pub window_id: i64,
    /// The observation context identifier.
    pub observation_context: String,
}

/// Hold a cached burst context.
#[derive(Debug, Clone, PartialEq)]
pub struct BurstContextSnapshot {
    /// The target process id.
    pub pid: i32,
    /// The target window id.
    pub window_id: i64,
    /// The observation context identifier.
    pub observation_context: String,
    /// The last refresh time on the injected clock.
    pub refreshed_at: Duration,
    /// The anchor generation at capture.
    pub anchor_generation: u64,
    /// The captured window frame.
    pub frame: WindowBounds,
}

impl BurstContextSnapshot {
    /// Return the cache key named by this snapshot.
    #[must_use]
    pub fn key(&self) -> BurstContextKey {
        BurstContextKey {
            pid: self.pid,
            window_id: self.window_id,
            observation_context: self.observation_context.clone(),
        }
    }
}

/// Hold the shared per-(pid, window, context) burst cache.
#[derive(Clone, Default)]
pub struct BurstContextCache {
    inner: Arc<Mutex<HashMap<BurstContextKey, BurstContextSnapshot>>>,
}

impl fmt::Debug for BurstContextCache {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BurstContextCache")
            .field("entries", &self.lock().len())
            .finish()
    }
}

impl BurstContextCache {
    /// Create an empty shared cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the cached snapshot for `key`, when present.
    #[must_use]
    pub fn get(&self, key: &BurstContextKey) -> Option<BurstContextSnapshot> {
        self.lock().get(key).cloned()
    }

    /// Insert or replace a snapshot under its own key.
    pub fn insert(&self, snapshot: BurstContextSnapshot) {
        let key = snapshot.key();
        self.lock().insert(key, snapshot);
    }

    /// Remove the snapshot for `key`.
    pub fn remove(&self, key: &BurstContextKey) {
        self.lock().remove(key);
    }

    /// Refresh the cached snapshot for `key` to `now` and return it.
    pub fn refresh(&self, key: &BurstContextKey, now: Duration) -> Option<BurstContextSnapshot> {
        let mut entries = self.lock();
        let snapshot = entries.get_mut(key)?;
        snapshot.refreshed_at = now;
        Some(snapshot.clone())
    }

    /// Return any single cached snapshot, when one is stored.
    #[must_use]
    pub fn any_snapshot(&self) -> Option<BurstContextSnapshot> {
        self.lock().values().next().cloned()
    }

    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    fn lock(&self) -> MutexGuard<'_, HashMap<BurstContextKey, BurstContextSnapshot>> {
        self.inner.lock().expect("a poisoned lock is a bug")
    }
}

/// Report the frame probe supplied to the decision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameProbe {
    /// A live window frame.
    Live(WindowBounds),
    /// No live window, with the sentinel rectangle.
    NoWindow(WindowBounds),
}

/// Hold the burst-context TTL policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurstContextPolicy {
    ttl_milliseconds: i64,
}

impl BurstContextPolicy {
    /// Create a policy with `ttl_milliseconds`.
    #[must_use]
    pub const fn new(ttl_milliseconds: i64) -> Self {
        Self { ttl_milliseconds }
    }

    /// Return the TTL in milliseconds.
    #[must_use]
    pub const fn ttl_milliseconds(self) -> i64 {
        self.ttl_milliseconds
    }

    /// Build a policy from one raw environment value.
    #[must_use]
    pub fn from_env_value(raw: Option<&str>) -> Self {
        Self::new(ttl_milliseconds(raw))
    }
}

impl Default for BurstContextPolicy {
    fn default() -> Self {
        Self::new(DEFAULT_TTL_MILLISECONDS)
    }
}

/// Parse a raw `ANTON_CU_BURST_CONTEXT_MS` value.
///
/// Return the default 2000 on a missing, blank or malformed value. A parsed
/// value is signed and never clamped.
#[must_use]
pub fn ttl_milliseconds(raw: Option<&str>) -> i64 {
    raw.map_or(DEFAULT_TTL_MILLISECONDS, |value| {
        value
            .trim()
            .parse::<i64>()
            .unwrap_or(DEFAULT_TTL_MILLISECONDS)
    })
}

/// Return true when the two frames are within `epsilon` on origin and size.
#[must_use]
pub fn frame_matches(a: &WindowBounds, b: &WindowBounds, epsilon: f64) -> bool {
    let dx = (a.x - b.x).abs();
    let dy = (a.y - b.y).abs();
    let dw = (a.width - b.width).abs();
    let dh = (a.height - b.height).abs();
    dx <= epsilon && dy <= epsilon && dw <= epsilon && dh <= epsilon
}

/// Decide whether a cached burst context can be reused.
#[must_use]
pub fn decide(
    policy: &BurstContextPolicy,
    cached: Option<&BurstContextSnapshot>,
    key: &BurstContextKey,
    now: Duration,
    verify_after: bool,
    current_anchor_generation: u64,
    probe: FrameProbe,
) -> BurstDecision {
    if policy.ttl_milliseconds < 1 {
        return BurstDecision::Disabled;
    }
    if verify_after {
        return BurstDecision::VerifyAfter;
    }
    let Some(snapshot) = cached else {
        return BurstDecision::NoContext;
    };
    if snapshot.observation_context.is_empty() {
        return BurstDecision::NoContext;
    }
    if snapshot.pid != key.pid
        || snapshot.window_id != key.window_id
        || snapshot.observation_context != key.observation_context
    {
        return BurstDecision::KeyChanged;
    }
    let ttl = Duration::from_millis(u64::try_from(policy.ttl_milliseconds).unwrap_or(u64::MAX));
    let elapsed = now.saturating_sub(snapshot.refreshed_at);
    if elapsed >= ttl {
        return BurstDecision::Expired;
    }
    if snapshot.anchor_generation != current_anchor_generation {
        return BurstDecision::AnchorInvalidated;
    }
    match probe {
        FrameProbe::Live(bounds) => {
            if frame_matches(&snapshot.frame, &bounds, FRAME_EPSILON) {
                BurstDecision::Reuse
            } else {
                BurstDecision::FrameChanged
            }
        }
        FrameProbe::NoWindow(rect) => {
            if rect.x != 0.0 || rect.y != 0.0 || rect.width != 0.0 || rect.height != 0.0 {
                BurstDecision::WindowGone
            } else {
                BurstDecision::Reuse
            }
        }
    }
}

/// Evaluate a verify-after request without invalidating the cached context.
#[must_use]
pub fn verify_after(
    policy: &BurstContextPolicy,
    cached: Option<&BurstContextSnapshot>,
    key: &BurstContextKey,
    now: Duration,
    current_anchor_generation: u64,
    probe: FrameProbe,
) -> BurstDecision {
    decide(
        policy,
        cached,
        key,
        now,
        true,
        current_anchor_generation,
        probe,
    )
}

/// Apply one decision to the cached snapshot.
///
/// Return the reused snapshot with `refreshed_at` set to `now` for
/// [`BurstDecision::Reuse`]. Invalidate the cache for tags in
/// [`INVALIDATE_MASK`] and leave it untouched for tags in [`SKIP_MASK`].
#[must_use]
pub fn apply_decision(
    cached: &mut Option<BurstContextSnapshot>,
    decision: BurstDecision,
    now: Duration,
) -> Option<BurstContextSnapshot> {
    if decision.invalidates() {
        *cached = None;
        return None;
    }
    if decision.is_skipped() {
        return None;
    }
    let snapshot = cached.as_mut()?;
    snapshot.refreshed_at = now;
    Some(snapshot.clone())
}

#[cfg(test)]
mod tests;
