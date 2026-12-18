// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag_paths` preflight, real-cursor guard and stroke batch (RE4 RT45).
//!
//! The preflight validates the per-path limits, checks the burst context and
//! permission, verifies the screenshot anchor is fresh within 2.0 s and clears
//! a stale anchor, refuses a pending editor write, and resolves the target
//! window frame. The real-cursor guard is on by default: it refuses a real
//! button-down inside the target window, then waits 0.1 s and refuses a cursor
//! intrusion or a pressed button during the dwell. Disabling the guard takes
//! `abort_if_cursor_in_window=false` or `ANTON_CU_DRAG_PATHS_CURSOR_ABORT=0`.
//! The strokes run inside one front-gated activation span and poll the shared
//! RT36 cancellation flag before each stroke. A mid-batch abort marks the
//! remaining paths false and never rolls back the delivered strokes.
//!
//! The burst check runs the RT47 decision ladder over the injected clock and
//! the live window frame probe behind the [`BurstCheck`] seam.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::input::burst::{
    self, BurstContextCache, BurstContextKey, BurstContextPolicy, BurstContextSnapshot, FrameProbe,
};
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::{PlatformError, WindowBounds};
use crate::tools::drag_paths::{
    Args, HOLD_MS_MAX, HOLD_MS_MIN, POINTS_MAX, POINTS_MIN, Path, STEP_MS_MAX, STEP_MS_MIN,
    STEPS_MAX, STEPS_MIN, STROKES_MAX, STROKES_MIN,
};

/// The anchor freshness window in seconds (2.0 s).
pub const ANCHOR_FRESHNESS: Duration = Duration::from_secs(2);

/// The cursor re-sample dwell before refusing an intrusion (0.1 s).
pub const CURSOR_RESAMPLE_DELAY: Duration = Duration::from_millis(100);

/// The target environment key that disables the cursor guard when set to `0`.
pub const CURSOR_ABORT_ENV: &str = "ANTON_CU_DRAG_PATHS_CURSOR_ABORT";

/// The 0.7.10 provenance environment key; the target never reads it.
pub const CURSOR_ABORT_PROVENANCE_ENV: &str = "KIMI_CU_DRAG_PATHS_CURSOR_ABORT";

/// The exact refusal when the Accessibility permission is missing.
pub const ERROR_PERMISSION_DENIED: &str = "permission denied";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The exact top-level path cardinality error.
pub const ERROR_PATHS_RANGE: &str = "paths must contain 1...500 items";

/// The exact per-path points cardinality error.
pub const ERROR_POINTS_RANGE: &str = "points must contain 2...1024 points";

/// The exact per-path non-finite point error.
pub const ERROR_POINT_FINITE: &str = "every point must be a finite [x, y] pair";

/// The exact per-path `hold_ms` range error.
pub const ERROR_HOLD_MS_RANGE: &str = "hold_ms must be in 0...1000";

/// The exact per-path `step_ms` range error.
pub const ERROR_STEP_MS_RANGE: &str = "step_ms must be in 0...100";

/// The exact per-path `steps` range error.
pub const ERROR_STEPS_RANGE: &str = "steps must be in 1...500";

/// The exact refusal when a real mouse button is down.
pub const ERROR_BUTTON_IN_WINDOW: &str =
    "the real mouse button is pressed inside the target window";

/// The exact refusal when the real cursor enters the target window.
pub const ERROR_CURSOR_INTRUSION: &str = "the real cursor moved inside the target window";

/// The refusal suffix before any stroke is posted.
pub const SUFFIX_REFUSING: &str = " \u{2014} refusing to post the batch (abort_if_cursor_in_window); wait for the real cursor to leave or rest and retry";

/// The mid-batch suffix when no stroke was posted.
pub const SUFFIX_NO_PATHS_POSTED: &str = " \u{2014} no paths posted (abort_if_cursor_in_window); wait for the real cursor to leave or rest and retry";

/// The mid-batch abort prefix before the delivered count.
pub const MID_BATCH_PREFIX: &str = " \u{2014} aborted mid-batch with ";

/// The mid-batch abort suffix after the delivered count.
pub const MID_BATCH_SUFFIX: &str = " paths posted (posted strokes are NOT rolled back); wait for the real cursor to leave or rest, re-observe the target, and resume from the first false entry in results";

/// The partial-delivery suffix after `<delivered>/<total>`.
pub const SUFFIX_REOBSERVE: &str = " strokes posted; re-observe before resuming";

/// The exact pending-editor-write refusal text (342 bytes).
pub const PENDING_WRITE_WITHHELD: &str = "screenshot withheld: this renderer's mirror lagged behind an issued edit while fully covered, so its backing image may still show pre-edit content. Old screenshot coordinates are invalid. Use the current AX tree for supported operations; a new screenshot requires the window to be fully exposed and repainted. No window was moved or activated";

/// The refusal when the pending-editor-write guard cannot be measured.
pub const ERROR_PENDING_GUARD_UNAVAILABLE: &str =
    "the pending editor-write guard is unavailable; refusing the batch";

/// The refusal when the screenshot anchor cannot be measured.
pub const ERROR_ANCHOR_UNAVAILABLE: &str =
    "the screenshot anchor could not be measured; call get_app_state again";

/// The bespoke `drag_paths` result envelope.
///
/// D-20 (RD-13): the target carries a top-level `ok` in addition to the
/// recovered fields `error`, `results`, `delivered`, `total`, `ms` and the
/// optional `cursor_in_window`. `error` is `null` on success; every other
/// optional field is omitted when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the batch executed without a refusal or failed stroke.
    pub ok: bool,
    /// The refusal text, or `null` on success.
    #[serde(default)]
    pub error: Option<String>,
    /// The per-path delivery outcomes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub results: Option<Vec<bool>>,
    /// The number of delivered paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<usize>,
    /// The total number of requested paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
    /// The elapsed wall time in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    /// Whether the real cursor intruded the target window, when sampled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_in_window: Option<bool>,
}

impl Result {
    /// Build the result from one outcome per path.
    ///
    /// The `results` vector is padded with `false` to `total` entries. The
    /// delivered count is the number of true entries, and `ok` is true only
    /// when there is no error and every path is delivered.
    #[must_use]
    pub fn from_results(
        results: Vec<bool>,
        total: usize,
        ms: i64,
        cursor_in_window: Option<bool>,
        error: Option<String>,
    ) -> Self {
        let mut results = results;
        results.resize(total, false);
        let delivered = results.iter().filter(|&&ok| ok).count();
        let ok = error.is_none() && delivered == total;
        Self {
            ok,
            error,
            results: Some(results),
            delivered: Some(delivered),
            total: Some(total),
            ms: Some(ms),
            cursor_in_window,
        }
    }

    /// Build the success result from the per-path outcomes.
    #[must_use]
    pub fn success(results: Vec<bool>, ms: i64, cursor_in_window: Option<bool>) -> Self {
        let total = results.len();
        Self::from_results(results, total, ms, cursor_in_window, None)
    }

    /// Build the failure result with every path marked false.
    #[must_use]
    pub fn failure(
        error: impl Into<String>,
        total: usize,
        ms: i64,
        cursor_in_window: Option<bool>,
    ) -> Self {
        Self::from_results(
            vec![false; total],
            total,
            ms,
            cursor_in_window,
            Some(error.into()),
        )
    }
}

/// Hold a screen point in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorPoint {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Hold one real-cursor sample.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorSample {
    /// The cursor position in screen points.
    pub point: CursorPoint,
    /// The bitmask of pressed mouse buttons; zero means none.
    pub buttons: u32,
}

/// Report the screenshot-anchor observation for the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorCheck {
    /// Return an anchor present with its age and whether the window exists.
    Fresh {
        /// The age of the anchor.
        age: Duration,
        /// Whether the target window still exists.
        window_present: bool,
    },
    /// Report that no anchor exists for the target.
    Missing,
    /// Report that the anchor could not be measured.
    Unmeasurable,
}

/// Hold the burst-context check inputs (RT47 seam).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BurstCheckRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The explicit window id, when present.
    pub window_id: Option<u32>,
    /// The screenshot id anchor, when present.
    pub screenshot_id: Option<String>,
}

/// Validate the burst context for one `drag_paths` request.
///
/// The seam keeps the preflight order unchanged: the production
/// [`BurstPolicyCheck`] runs the RT47 decision ladder against the cache.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait BurstCheck {
    /// Return true when a burst context exists for `request`.
    fn has_context(&self, request: &BurstCheckRequest) -> bool;
}

/// The sentinel non-zero rectangle for a missing window probe.
const NO_WINDOW_PROBE: WindowBounds = WindowBounds {
    x: 1.0,
    y: 0.0,
    width: 0.0,
    height: 0.0,
};

/// The real burst-context check backed by the RT47 decision ladder.
///
/// The check reads `ANTON_CU_BURST_CONTEXT_MS` through the host, evaluates the
/// pure decision over the injected clock and the live window frame probe, and
/// applies the decision to the shared per-key cache. An invalidating tag drops
/// the entry, a skipped tag leaves it untouched, `NoContext` records the first
/// snapshot for a live window, and `Reuse` refreshes `refreshed_at`.
pub struct BurstPolicyCheck<'a> {
    policy: BurstContextPolicy,
    cache: BurstContextCache,
    clock: &'a dyn Clock,
    host: &'a dyn DragPathsHost,
    anchor_generation: u64,
}

impl fmt::Debug for BurstPolicyCheck<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BurstPolicyCheck")
            .field("policy", &self.policy)
            .field("anchor_generation", &self.anchor_generation)
            .finish_non_exhaustive()
    }
}

impl<'a> BurstPolicyCheck<'a> {
    /// Build the check over `host` and `clock`, reading the TTL from the host.
    #[must_use]
    pub fn new(host: &'a dyn DragPathsHost, clock: &'a dyn Clock) -> Self {
        let raw = host.env_value(burst::TTL_ENV);
        let policy = BurstContextPolicy::from_env_value(raw.as_deref());
        Self::with_policy(host, clock, policy, None)
    }

    /// Build the check over a shared persistent cache.
    #[must_use]
    pub fn with_shared_cache(
        host: &'a dyn DragPathsHost,
        clock: &'a dyn Clock,
        policy: BurstContextPolicy,
        cache: BurstContextCache,
    ) -> Self {
        Self {
            policy,
            cache,
            clock,
            host,
            anchor_generation: 0,
        }
    }

    /// Build the check with an explicit policy and optional cached snapshot.
    #[must_use]
    pub fn with_policy(
        host: &'a dyn DragPathsHost,
        clock: &'a dyn Clock,
        policy: BurstContextPolicy,
        cached: Option<BurstContextSnapshot>,
    ) -> Self {
        let cache = BurstContextCache::new();
        if let Some(snapshot) = cached {
            cache.insert(snapshot);
        }
        Self::with_shared_cache(host, clock, policy, cache)
    }

    /// Return the active TTL policy.
    #[must_use]
    pub const fn policy(&self) -> BurstContextPolicy {
        self.policy
    }

    /// Return the cached snapshot, when present.
    #[must_use]
    pub fn cached(&self) -> Option<BurstContextSnapshot> {
        self.cache.any_snapshot()
    }
}

impl BurstCheck for BurstPolicyCheck<'_> {
    fn has_context(&self, request: &BurstCheckRequest) -> bool {
        let key = BurstContextKey {
            pid: request.pid,
            window_id: request.window_id.map_or(0, i64::from),
            observation_context: request.screenshot_id.clone().unwrap_or_default(),
        };
        let probe = match self.host.window_frame(request.pid, request.window_id) {
            Some(frame) => FrameProbe::Live(frame),
            None => FrameProbe::NoWindow(NO_WINDOW_PROBE),
        };
        let now = self.clock.now();
        let cached = self.cache.get(&key);
        let decision = burst::decide(
            &self.policy,
            cached.as_ref(),
            &key,
            now,
            false,
            self.anchor_generation,
            probe,
        );
        if decision.invalidates() {
            self.cache.remove(&key);
            return false;
        }
        if decision == burst::BurstDecision::NoContext {
            if let FrameProbe::Live(frame) = probe {
                if !key.observation_context.is_empty() {
                    self.cache.insert(BurstContextSnapshot {
                        pid: key.pid,
                        window_id: key.window_id,
                        observation_context: key.observation_context.clone(),
                        refreshed_at: now,
                        anchor_generation: self.anchor_generation,
                        frame,
                    });
                }
            }
            return false;
        }
        if decision.is_skipped() {
            return false;
        }
        if decision == burst::BurstDecision::Reuse {
            return self.cache.refresh(&key, now).is_some();
        }
        false
    }
}

/// Hold the decoded inputs of one `drag_paths` call.
#[derive(Debug, Clone, PartialEq)]
pub struct DragPathsRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The explicit window id, when present.
    pub window_id: Option<u32>,
    /// The screenshot id anchor, when present.
    pub screenshot_id: Option<String>,
    /// The requested strokes.
    pub paths: Vec<Path>,
    /// Whether to abort on real-cursor intrusion; `None` uses the default.
    pub abort_if_cursor_in_window: Option<bool>,
}

impl DragPathsRequest {
    /// Map the decoded `drag_paths` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: Args) -> Self {
        Self {
            pid,
            window_id: args.window_id,
            screenshot_id: args.screenshot_id,
            paths: args.paths,
            abort_if_cursor_in_window: args.abort_if_cursor_in_window,
        }
    }

    /// Return true when an explicit window or screenshot anchor applies.
    #[must_use]
    pub fn needs_anchor(&self) -> bool {
        self.screenshot_id.is_some() || self.window_id.is_some()
    }
}

/// Hold the cancellation poll inputs for one `drag_paths` call.
pub struct DragPathsControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `drag_paths` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait DragPathsHost {
    /// Read one environment value for the cursor-guard selector.
    fn env_value(&self, key: &str) -> Option<String>;

    /// Return true when the Accessibility permission is granted.
    fn permissions_granted(&self) -> bool;

    /// Observe the screenshot anchor for the target.
    fn anchor_check(
        &self,
        pid: i32,
        window_id: Option<u32>,
        screenshot_id: Option<String>,
    ) -> AnchorCheck;

    /// Clear the stale anchor for the target.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when no anchor store can be cleared.
    fn clear_anchor(
        &self,
        pid: i32,
        window_id: Option<u32>,
    ) -> std::result::Result<(), PlatformError>;

    /// Return whether the target has a pending editor write.
    ///
    /// `None` means the guard could not be measured.
    fn has_pending_editor_write(&self, pid: i32, window_id: Option<u32>) -> Option<bool>;

    /// Return the target window frame, when present.
    fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds>;

    /// Return the current real-cursor position and pressed buttons.
    fn cursor_sample(&self) -> Option<CursorSample>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);

    /// Begin the front-gated activation span; return whether it activated.
    fn begin_activation(&self, pid: i32) -> bool;

    /// End the front-gated activation span.
    fn end_activation(&self, pid: i32, activated: bool);

    /// Deliver one stroke to `pid`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the stroke cannot be delivered.
    fn deliver_stroke(&self, pid: i32, path: &Path) -> std::result::Result<(), PlatformError>;
}

/// Validate the `paths` cardinality, point bounds and per-path ranges.
///
/// The cardinality error has no path prefix. Every per-path error starts with
/// `paths[i]: `.
///
/// # Errors
///
/// Return the first exact validation message.
pub fn validate_paths(paths: &[Path]) -> std::result::Result<(), String> {
    if paths.len() < STROKES_MIN || paths.len() > STROKES_MAX {
        return Err(ERROR_PATHS_RANGE.to_owned());
    }
    for (index, path) in paths.iter().enumerate() {
        validate_path(index, path)?;
    }
    Ok(())
}

fn validate_path(index: usize, path: &Path) -> std::result::Result<(), String> {
    let prefix = format!("paths[{index}]: ");
    if path.points.len() < POINTS_MIN || path.points.len() > POINTS_MAX {
        return Err(format!("{prefix}{ERROR_POINTS_RANGE}"));
    }
    if path
        .points
        .iter()
        .any(|&[x, y]| !x.is_finite() || !y.is_finite())
    {
        return Err(format!("{prefix}{ERROR_POINT_FINITE}"));
    }
    if let Some(hold_ms) = path.hold_ms {
        if !(HOLD_MS_MIN..=HOLD_MS_MAX).contains(&hold_ms) {
            return Err(format!("{prefix}{ERROR_HOLD_MS_RANGE}"));
        }
    }
    if let Some(step_ms) = path.step_ms {
        if !(STEP_MS_MIN..=STEP_MS_MAX).contains(&step_ms) {
            return Err(format!("{prefix}{ERROR_STEP_MS_RANGE}"));
        }
    }
    if let Some(steps) = path.steps {
        if !(STEPS_MIN..=STEPS_MAX).contains(&steps) {
            return Err(format!("{prefix}{ERROR_STEPS_RANGE}"));
        }
    }
    Ok(())
}

/// Return true when `age` is within the 2.0 s anchor freshness window.
#[must_use]
pub fn anchor_is_fresh(age: Duration) -> bool {
    age <= ANCHOR_FRESHNESS
}

/// Return true when the cursor guard is enabled.
///
/// An explicit `flag` wins. An absent flag defaults to on unless the
/// environment value is exactly `"0"`.
#[must_use]
pub fn cursor_guard_enabled(flag: Option<bool>, env_value: Option<&str>) -> bool {
    match flag {
        Some(value) => value,
        None => env_value != Some("0"),
    }
}

/// Return true when `point` lies in the half-open rectangle of `window`.
///
/// The minimum edges are inside and the maximum edges are outside, matching
/// `CGRectContainsPoint`.
#[must_use]
pub fn point_in_window(point: CursorPoint, window: &WindowBounds) -> bool {
    point.x >= window.x
        && point.x < window.x + window.width
        && point.y >= window.y
        && point.y < window.y + window.height
}

/// Return the refusal reason for one cursor sample, when it intrudes.
#[must_use]
pub fn cursor_intrusion_reason(
    sample: Option<&CursorSample>,
    window: &WindowBounds,
) -> Option<&'static str> {
    let sample = sample?;
    if sample.buttons != 0 {
        return Some(ERROR_BUTTON_IN_WINDOW);
    }
    if point_in_window(sample.point, window) {
        return Some(ERROR_CURSOR_INTRUSION);
    }
    None
}

/// Compose the pre-batch refusal message for `reason`.
#[must_use]
pub fn refusal_message(reason: &str) -> String {
    format!("{reason}{SUFFIX_REFUSING}")
}

/// Compose the mid-batch abort message for `reason` and `delivered`.
#[must_use]
pub fn mid_batch_message(reason: &str, delivered: usize) -> String {
    if delivered == 0 {
        format!("{reason}{SUFFIX_NO_PATHS_POSTED}")
    } else {
        format!("{reason}{MID_BATCH_PREFIX}{delivered}{MID_BATCH_SUFFIX}")
    }
}

/// Run one `drag_paths` request through the injected host.
#[must_use]
pub fn drag_paths(
    request: &DragPathsRequest,
    host: &dyn DragPathsHost,
    burst: &dyn BurstCheck,
    control: &DragPathsControl<'_>,
) -> Result {
    let total = request.paths.len();
    if let Some(result) = stop_result(control, total, 0) {
        return result;
    }
    if let Err(error) = validate_paths(&request.paths) {
        return Result::failure(error, total, 0, None);
    }
    let has_burst = burst.has_context(&BurstCheckRequest {
        pid: request.pid,
        window_id: request.window_id,
        screenshot_id: request.screenshot_id.clone(),
    });
    if !has_burst && !host.permissions_granted() {
        return Result::failure(ERROR_PERMISSION_DENIED, total, 0, None);
    }
    let rect = match preflight_target(request, host) {
        Ok(rect) => rect,
        Err(error) => return Result::failure(error, total, 0, None),
    };
    let start = control.clock.now();
    let enabled = guard_enabled(request, host);
    if let Some(reason) = enabled.then(|| pre_batch_guard(host, &rect)).flatten() {
        let ms = elapsed_ms(control.clock, start);
        return Result::failure(refusal_message(reason), total, ms, Some(true));
    }
    run_batch(
        request,
        host,
        control,
        BatchState {
            total,
            start,
            enabled,
            rect,
        },
    )
}

struct BatchState {
    total: usize,
    start: Duration,
    enabled: bool,
    rect: WindowBounds,
}

fn guard_enabled(request: &DragPathsRequest, host: &dyn DragPathsHost) -> bool {
    let env_value = if request.abort_if_cursor_in_window.is_none() {
        host.env_value(CURSOR_ABORT_ENV)
    } else {
        None
    };
    cursor_guard_enabled(request.abort_if_cursor_in_window, env_value.as_deref())
}

fn preflight_target(
    request: &DragPathsRequest,
    host: &dyn DragPathsHost,
) -> std::result::Result<WindowBounds, String> {
    if request.needs_anchor() {
        match host.anchor_check(
            request.pid,
            request.window_id,
            request.screenshot_id.clone(),
        ) {
            AnchorCheck::Missing => return Err(anchor_missing_message(request)),
            AnchorCheck::Unmeasurable => return Err(ERROR_ANCHOR_UNAVAILABLE.to_owned()),
            AnchorCheck::Fresh {
                age,
                window_present,
            } => {
                if !anchor_is_fresh(age) {
                    let _ = host.clear_anchor(request.pid, request.window_id);
                    return Err(anchor_stale_message(request, window_present));
                }
            }
        }
    }
    match host.has_pending_editor_write(request.pid, request.window_id) {
        Some(true) => return Err(PENDING_WRITE_WITHHELD.to_owned()),
        Some(false) => {}
        None => return Err(ERROR_PENDING_GUARD_UNAVAILABLE.to_owned()),
    }
    host.window_frame(request.pid, request.window_id)
        .ok_or_else(|| window_unavailable_message(request))
}

fn anchor_missing_message(request: &DragPathsRequest) -> String {
    if let Some(screenshot_id) = &request.screenshot_id {
        format!("screenshot_id {screenshot_id} is stale; call get_app_state again")
    } else {
        window_unavailable_message(request)
    }
}

fn anchor_stale_message(request: &DragPathsRequest, window_present: bool) -> String {
    if window_present {
        format!(
            "window_id {} moved or resized since its screenshot \u{2014} call get_app_state again",
            request.window_id.unwrap_or_default()
        )
    } else {
        window_unavailable_message(request)
    }
}

fn window_unavailable_message(request: &DragPathsRequest) -> String {
    format!(
        "window_id {} is no longer available \u{2014} call get_app_state again",
        request.window_id.unwrap_or_default()
    )
}

fn is_button_down_inside(sample: Option<&CursorSample>, window: &WindowBounds) -> bool {
    sample.is_some_and(|sample| sample.buttons != 0 && point_in_window(sample.point, window))
}

fn pre_batch_guard(host: &dyn DragPathsHost, window: &WindowBounds) -> Option<&'static str> {
    for phase in 0..2 {
        let sample = host.cursor_sample();
        if phase == 0 {
            if is_button_down_inside(sample.as_ref(), window) {
                return Some(ERROR_BUTTON_IN_WINDOW);
            }
            host.sleep(CURSOR_RESAMPLE_DELAY);
        } else if let Some(reason) = cursor_intrusion_reason(sample.as_ref(), window) {
            return Some(reason);
        }
    }
    None
}

fn run_batch(
    request: &DragPathsRequest,
    host: &dyn DragPathsHost,
    control: &DragPathsControl<'_>,
    state: BatchState,
) -> Result {
    let activated = host.begin_activation(request.pid);
    let mut results = Vec::with_capacity(state.total);
    for path in &request.paths {
        if let Some(stop) = poll_stop(control.cancel, control.clock, control.deadline) {
            let error = stop_text(stop);
            let ms = elapsed_ms(control.clock, state.start);
            host.end_activation(request.pid, activated);
            return Result::from_results(results, state.total, ms, None, Some(error.to_owned()));
        }
        if state.enabled && !results.is_empty() {
            if let Some(reason) =
                cursor_intrusion_reason(host.cursor_sample().as_ref(), &state.rect)
            {
                let delivered = results.iter().filter(|&&ok| ok).count();
                let ms = elapsed_ms(control.clock, state.start);
                let error = mid_batch_message(reason, delivered);
                host.end_activation(request.pid, activated);
                return Result::from_results(results, state.total, ms, Some(true), Some(error));
            }
        }
        results.push(host.deliver_stroke(request.pid, path).is_ok());
    }
    host.end_activation(request.pid, activated);
    let delivered = results.iter().filter(|&&ok| ok).count();
    let ms = elapsed_ms(control.clock, state.start);
    let cursor_in_window = state.enabled.then_some(false);
    if delivered == state.total {
        Result::success(results, ms, cursor_in_window)
    } else {
        let error = format!("{delivered}/{}{SUFFIX_REOBSERVE}", state.total);
        Result::from_results(results, state.total, ms, cursor_in_window, Some(error))
    }
}

fn stop_text(reason: StopReason) -> &'static str {
    match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    }
}

fn stop_result(control: &DragPathsControl<'_>, total: usize, ms: i64) -> Option<Result> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    Some(Result::failure(stop_text(reason), total, ms, None))
}

fn elapsed_ms(clock: &dyn Clock, start: Duration) -> i64 {
    let elapsed = clock.now().saturating_sub(start);
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests;
