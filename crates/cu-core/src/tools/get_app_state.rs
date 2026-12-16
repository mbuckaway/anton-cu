// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `get_app_state` arguments, schema and result shell.

use std::collections::HashSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::clock::Clock;
use crate::observation::page::{
    Page, PageError, PageLease, PageReadContext, read_page, validate_page_args,
};
use crate::observation::render::{
    NodePage, RenderOptions, node_page_with_filter, render_app_state,
};
use crate::observation::snapshot::AxSnapshot;
use crate::observation::snapshot::store::{ObservedSnapshotStore, SnapshotPublish};
use crate::platform::{
    AppClassification, CaptureRequest, ObservationProvider, Permissions, PlatformError,
    PlatformWindow, ProcessAndWindows,
};
use crate::result::PermissionRecovery;
use crate::tools::resolve::{ERROR_NO_TARGET_APP, resolve_pid, stale_window_message};

/// The lossy decode failure text.
pub const ERROR_INVALID_ARGS: &str = "invalid observation arguments; mode must be full, image, or ax; view must be compact or interactive; screenshot_detail must be standard or high";

/// The refusal when both `app` and `pid` are absent.
pub const ERROR_APP_OR_PID_REQUIRED: &str = "app or pid required";

/// The refusal for an unresolved target app.
pub const ERROR_NO_TARGET: &str = ERROR_NO_TARGET_APP;

/// The hard cap on the capture budget.
pub const CAPTURE_CAP: Duration = Duration::from_secs(10);

/// The maximum number of extra windows attached to one observation.
///
/// The schema artifact gives no `maxItems` bound, and its description states
/// "max 3", so capture stops after this many extra windows and the warning
/// reports the withheld count for the full requested list.
pub const MAX_EXTRA_WINDOWS: usize = 3;

/// The prefix of the withheld-extra-windows warning.
pub const WARNING_WITHHELD_PREFIX: &str = "additional window images withheld ";

/// The minimum raw-node offset.
pub const OFFSET_MIN: i64 = 0;

/// The maximum raw-node offset.
pub const OFFSET_MAX: i64 = 4000;

/// The minimum page limit.
pub const LIMIT_MIN: i64 = 1;

/// The maximum page limit.
pub const LIMIT_MAX: i64 = 1000;

/// The default page limit.
pub const LIMIT_DEFAULT: i64 = 120;

/// A window-local rectangle in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// Horizontal origin.
    pub x: f64,
    /// Vertical origin.
    pub y: f64,
    /// Rectangle width.
    pub width: f64,
    /// Rectangle height.
    pub height: f64,
}

pub(crate) fn rect_schema() -> Value {
    json!({
        "properties": {
            "height": {"type": "number"},
            "width": {"type": "number"},
            "x": {"type": "number"},
            "y": {"type": "number"}
        },
        "required": ["x", "y", "width", "height"],
        "type": "object"
    })
}

/// The observation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// AX text plus a screenshot.
    Full,
    /// Image only.
    Image,
    /// AX text only; the default.
    #[default]
    Ax,
}

/// The structured-node delivery mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeDelivery {
    /// All structured nodes; the default.
    #[default]
    Full,
    /// Changed nodes after a root baseline.
    Incremental,
}

/// The AX presentation view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// Actionable elements and read-only text; the default.
    #[default]
    Compact,
    /// Action targets and labels.
    Interactive,
}

/// The screenshot detail level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotDetail {
    /// The standard detail level.
    Standard,
    /// The high detail level.
    High,
}

/// The decoded arguments of `get_app_state`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// Extra window ids to inspect.
    ///
    /// Decode deduplicates the list while preserving the full requested set;
    /// capture takes at most [`MAX_EXTRA_WINDOWS`] and warns about the rest.
    pub additional_window_ids: Option<Vec<u32>>,
    /// The bundle id filter.
    pub app: Option<String>,
    /// A case-insensitive filter on rendered AX lines.
    pub ax_filter: Option<String>,
    /// Return the full tree instead of a diff.
    pub disable_diff: Option<bool>,
    /// The observation mode; default ax.
    pub mode: Mode,
    /// The structured-node delivery mode; default full.
    pub node_delivery: NodeDelivery,
    /// The process id filter.
    pub pid: Option<i32>,
    /// A window-local capture sub-region.
    pub rect: Option<Rect>,
    /// The screenshot detail level.
    pub screenshot_detail: Option<ScreenshotDetail>,
    /// The zero-based raw DFS node offset.
    pub offset: Option<i64>,
    /// Raw nodes per page; default 120.
    pub limit: i64,
    /// The saved-page snapshot id.
    pub snapshot_id: Option<String>,
    /// The AX presentation view; default compact.
    pub view: View,
    /// Inspect this window instead of the primary window.
    pub window_id: Option<u32>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            additional_window_ids: None,
            app: None,
            ax_filter: None,
            disable_diff: None,
            mode: Mode::default(),
            node_delivery: NodeDelivery::default(),
            pid: None,
            rect: None,
            screenshot_detail: None,
            offset: None,
            limit: LIMIT_DEFAULT,
            snapshot_id: None,
            view: View::default(),
            window_id: None,
        }
    }
}

/// The fixture-proven shell of the `get_app_state` result.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Result {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The target process id; zero on failure.
    pub pid: i32,
    /// The bundle id; empty on failure.
    pub app_bundle: String,
    /// Whether the app is Electron-like.
    pub is_electron: bool,
    /// The number of captured nodes.
    pub node_count: usize,
    /// Whether capture or filtering truncated the tree.
    pub truncated: bool,
    /// The rendered AX text; empty on failure or image-only success.
    pub tree_text: String,
    /// The saved snapshot id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    /// Whether more saved nodes remain.
    pub has_more: bool,
    /// The next raw-node offset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<i64>,
    /// Whether the app is CEF-like.
    pub has_cef: bool,
    /// Whether the app exposes a Chromium input surface.
    pub has_chromium_input_surface: bool,
    /// The permission recovery record, when a permission gate refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery: Option<PermissionRecovery>,
    /// The failure text, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Result {
    /// Build the defaults-plus-one-error failure result.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            error: Some(error.into()),
            ..Self::default()
        }
    }

    /// Build a permission failure carrying its recovery record.
    #[must_use]
    pub fn permission_failure(recovery: PermissionRecovery, message: impl Into<String>) -> Self {
        Self {
            recovery: Some(recovery),
            error: Some(message.into()),
            ..Self::default()
        }
    }

    /// Convert the result to its JSON wire value.
    #[must_use]
    pub fn into_value(self) -> Value {
        let mut map = Map::new();
        map.insert("ok".to_owned(), json!(self.ok));
        map.insert("pid".to_owned(), json!(self.pid));
        map.insert("app_bundle".to_owned(), json!(self.app_bundle));
        map.insert("is_electron".to_owned(), json!(self.is_electron));
        map.insert("node_count".to_owned(), json!(self.node_count));
        map.insert("truncated".to_owned(), json!(self.truncated));
        map.insert("tree_text".to_owned(), json!(self.tree_text));
        if let Some(snapshot_id) = self.snapshot_id {
            map.insert("snapshot_id".to_owned(), json!(snapshot_id));
        }
        map.insert("has_more".to_owned(), json!(self.has_more));
        if let Some(next_offset) = self.next_offset {
            map.insert("next_offset".to_owned(), json!(next_offset));
        }
        map.insert("has_cef".to_owned(), json!(self.has_cef));
        map.insert(
            "has_chromium_input_surface".to_owned(),
            json!(self.has_chromium_input_surface),
        );
        if let Some(recovery) = self.recovery {
            map.insert("recovery".to_owned(), json!(recovery));
        }
        if let Some(error) = self.error {
            map.insert("error".to_owned(), json!(error));
        }
        Value::Object(map)
    }
}

/// Hold the platform and state references for one observation.
pub struct RunContext<'a> {
    /// The process and window platform seam.
    pub apps: &'a dyn ProcessAndWindows,
    /// The accessibility observation provider.
    pub provider: &'a dyn ObservationProvider,
    /// The permission probe.
    pub permissions: &'a dyn Permissions,
    /// The monotonic clock.
    pub clock: &'a dyn Clock,
    /// The per-connection snapshot store.
    pub store: &'a mut ObservedSnapshotStore,
}

impl std::fmt::Debug for RunContext<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RunContext")
            .field("apps", &"<dyn ProcessAndWindows>")
            .field("provider", &"<dyn ObservationProvider>")
            .field("permissions", &"<dyn Permissions>")
            .field("clock", &"<dyn Clock>")
            .field("store", self.store)
            .finish()
    }
}

/// Report one `get_app_state` decode failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgsError {
    /// The arguments did not decode.
    InvalidArguments,
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_INVALID_ARGS)
    }
}

impl std::error::Error for ArgsError {}

impl From<ArgsError> for String {
    fn from(error: ArgsError) -> Self {
        error.to_string()
    }
}

/// Normalize decoded extra window ids: keep first-seen order and drop
/// duplicates without truncating, so the withheld count stays observable.
fn normalize_extra_window_ids(ids: Vec<u32>) -> Vec<u32> {
    let mut seen = HashSet::new();
    let mut normalized = Vec::with_capacity(ids.len());
    for id in ids {
        if seen.insert(id) {
            normalized.push(id);
        }
    }
    normalized
}

/// Decode `get_app_state` arguments from a JSON object.
///
/// # Errors
///
/// Return [`ArgsError::InvalidArguments`] when the object does not decode.
pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Args, ArgsError> {
    let mut args: Args =
        crate::tools::decode_arguments(arguments).map_err(|_| ArgsError::InvalidArguments)?;
    if let Some(ids) = args.additional_window_ids.take() {
        args.additional_window_ids = Some(normalize_extra_window_ids(ids));
    }
    Ok(args)
}

/// Decode the arguments and run `get_app_state`.
#[must_use]
pub fn run_arguments(context: RunContext<'_>, arguments: &Map<String, Value>) -> Result {
    match from_arguments(arguments) {
        Ok(args) => run(context, args),
        Err(error) => Result::failure(error.to_string()),
    }
}

/// Run `get_app_state` in the recovered gate order.
#[must_use]
pub fn run(context: RunContext<'_>, args: Args) -> Result {
    if let Err(error) = validate_page_args(&args) {
        return Result::failure(error.message());
    }
    if let Some(error) = explicit_target_error(args.pid, args.app.as_deref()) {
        return Result::failure(error);
    }
    let RunContext {
        apps,
        provider,
        permissions,
        clock,
        store,
    } = context;
    if args.snapshot_id.is_some() {
        return serve_saved_page(store, clock, args.pid, &args);
    }
    let pid = match resolve_target(apps, &args) {
        Ok(pid) => pid,
        Err(result) => return *result,
    };
    if let Some(result) = permission_gate(permissions, &args) {
        return result;
    }
    let windows = match apps.windows() {
        Ok(windows) => windows,
        Err(error) => return Result::failure(error.to_string()),
    };
    let target_window = match lookup_window(&windows, &args, pid) {
        Ok(window) => window,
        Err(result) => return *result,
    };
    let app_bundle = apps
        .app_label(pid)
        .and_then(|label| label.preferred_name().map(str::to_owned));
    if args.mode == Mode::Image {
        return image_result(provider, pid, app_bundle, target_window.as_ref());
    }
    run_ax(AxRun {
        provider,
        clock,
        store,
        pid,
        app_bundle,
        target_window,
        windows,
        args: &args,
    })
}

struct AxRun<'a> {
    provider: &'a dyn ObservationProvider,
    clock: &'a dyn Clock,
    store: &'a mut ObservedSnapshotStore,
    pid: i32,
    app_bundle: Option<String>,
    target_window: Option<PlatformWindow>,
    windows: Vec<PlatformWindow>,
    args: &'a Args,
}

fn run_ax(context: AxRun<'_>) -> Result {
    let AxRun {
        provider,
        clock,
        store,
        pid,
        app_bundle,
        target_window,
        windows,
        args,
    } = context;
    let classification = classify_and_prime(provider, pid);
    if let Err(error) = provider.acquire_monitor(pid) {
        return Result::failure(error.to_string());
    }
    let primary_window = target_window.as_ref().map(|window| window.window_id);
    let mut snapshot = match capture_primary(provider, pid, primary_window) {
        Ok(snapshot) => snapshot,
        Err(result) => return *result,
    };
    let started = clock.now();
    let extras = extra_window_ids(args, &windows, pid, primary_window);
    let (captured_extras, cap_hit) = match capture_extras(provider, clock, pid, started, &extras) {
        Ok(outcome) => outcome,
        Err(result) => return *result,
    };
    let warning = extra_window_warning(cap_hit, extras.len(), captured_extras);
    if args.mode != Mode::Ax {
        if let Err(error) = provider.readback_capture(pid, primary_window) {
            return Result::failure(error.to_string());
        }
    }
    let truncated = snapshot.truncated || cap_hit;
    let node_count = snapshot.node_count.max(snapshot.nodes.len());
    snapshot.pid = pid;
    if snapshot.app.is_empty() {
        snapshot.app = app_bundle.clone().unwrap_or_default();
    }
    snapshot.node_count = node_count;
    let (has_more, next_offset) = pagination(args, node_count);
    let window_title = target_window
        .as_ref()
        .map(|window| window.title.as_str())
        .filter(|title| !title.is_empty());
    let mut tree_text = render_app_state(
        &snapshot,
        RenderOptions {
            bundle_id: app_bundle.as_deref(),
            window_title,
            ax_filter: args.ax_filter.as_deref(),
            view: args.view,
        },
    );
    if let Some(warning) = warning {
        append_warning(&mut tree_text, &warning);
    }
    let snapshot_id = store.publish(SnapshotPublish {
        pid,
        snapshot,
        captured_at: started,
    });
    store.set_page_lease(Some(PageLease {
        pid,
        id: snapshot_id.clone(),
        filter: args.ax_filter.clone().unwrap_or_default(),
        bundle: app_bundle.clone().unwrap_or_default(),
        app_selector: args.app.clone(),
        started_at: started.as_secs_f64(),
    }));
    Result {
        ok: true,
        pid,
        app_bundle: app_bundle.unwrap_or_default(),
        is_electron: classification.is_electron,
        node_count,
        truncated,
        tree_text,
        snapshot_id: Some(snapshot_id),
        has_more,
        next_offset,
        has_cef: classification.has_cef,
        has_chromium_input_surface: classification.has_chromium_input_surface,
        recovery: None,
        error: None,
    }
}

fn classify_and_prime(provider: &dyn ObservationProvider, pid: i32) -> AppClassification {
    let classification = provider.classify_app(pid);
    if classification.needs_chromium_prime() {
        provider.prime_chromium_ax(pid);
    }
    classification
}

fn capture_primary(
    provider: &dyn ObservationProvider,
    pid: i32,
    primary_window: Option<u32>,
) -> std::result::Result<AxSnapshot, Box<Result>> {
    let request = CaptureRequest {
        pid,
        window_id: primary_window,
    };
    provider
        .capture_snapshot(&request)
        .map_err(|error| Box::new(Result::failure(error.to_string())))
}

fn extra_window_warning(
    cap_hit: bool,
    extra_count: usize,
    captured_extras: usize,
) -> Option<String> {
    let withheld = extra_count.saturating_sub(captured_extras);
    (cap_hit || extra_count > MAX_EXTRA_WINDOWS)
        .then(|| format!("{WARNING_WITHHELD_PREFIX}{withheld}"))
}

fn append_warning(tree_text: &mut String, warning: &str) {
    if !tree_text.is_empty() {
        tree_text.push('\n');
    }
    tree_text.push_str(warning);
}

fn image_result(
    provider: &dyn ObservationProvider,
    pid: i32,
    app_bundle: Option<String>,
    target_window: Option<&PlatformWindow>,
) -> Result {
    if let Err(error) = provider.readback_capture(pid, target_window.map(|window| window.window_id))
    {
        return Result::failure(error.to_string());
    }
    Result {
        ok: true,
        pid,
        app_bundle: app_bundle.unwrap_or_default(),
        tree_text: String::new(),
        ..Result::default()
    }
}

fn resolve_target(
    apps: &dyn ProcessAndWindows,
    args: &Args,
) -> std::result::Result<i32, Box<Result>> {
    match resolve_pid(apps, args.pid, args.app.as_deref(), true) {
        Ok(Some(pid)) => Ok(pid),
        Ok(None) => Err(Box::new(Result::failure(ERROR_NO_TARGET))),
        Err(error) => Err(Box::new(Result::failure(error.to_string()))),
    }
}

fn explicit_target_error(pid: Option<i32>, app: Option<&str>) -> Option<String> {
    if pid.is_none() && app.is_none_or(str::is_empty) {
        Some(ERROR_APP_OR_PID_REQUIRED.to_owned())
    } else {
        None
    }
}

fn permission_gate(permissions: &dyn Permissions, args: &Args) -> Option<Result> {
    let needs_ax = args.mode != Mode::Image;
    let needs_screen = args.mode != Mode::Ax;
    let status = permissions.status();
    if needs_ax && !status.accessibility {
        return Some(Result::permission_failure(
            PermissionRecovery::accessibility(),
            PlatformError::Denied.to_string(),
        ));
    }
    if needs_screen && !status.screen_recording {
        return Some(Result::permission_failure(
            PermissionRecovery::screen_recording(),
            PlatformError::Denied.to_string(),
        ));
    }
    None
}

fn lookup_window(
    windows: &[PlatformWindow],
    args: &Args,
    pid: i32,
) -> std::result::Result<Option<PlatformWindow>, Box<Result>> {
    if let Some(window_id) = args.window_id {
        let window = windows
            .iter()
            .find(|window| window.window_id == window_id && window.pid == pid)
            .cloned()
            .ok_or_else(|| Box::new(Result::failure(stale_window_message(window_id))))?;
        return Ok(Some(window));
    }
    Ok(windows
        .iter()
        .find(|window| {
            window.pid == pid
                && window.layer == crate::tools::MAIN_WINDOW_LAYER
                && window.bounds.width > crate::tools::MIN_WINDOW_SIDE_POINTS
                && window.bounds.height > crate::tools::MIN_WINDOW_SIDE_POINTS
        })
        .cloned())
}

fn extra_window_ids(
    args: &Args,
    windows: &[PlatformWindow],
    pid: i32,
    primary: Option<u32>,
) -> Vec<u32> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    if let Some(explicit) = &args.additional_window_ids {
        for window_id in explicit {
            if Some(*window_id) != primary && seen.insert(*window_id) {
                ids.push(*window_id);
            }
        }
    }
    for window in windows {
        let eligible = window.pid == pid
            && window.layer == crate::tools::MAIN_WINDOW_LAYER
            && window.bounds.width > crate::tools::MIN_WINDOW_SIDE_POINTS
            && window.bounds.height > crate::tools::MIN_WINDOW_SIDE_POINTS
            && Some(window.window_id) != primary
            && seen.insert(window.window_id);
        if eligible {
            ids.push(window.window_id);
        }
    }
    ids
}

fn capture_extras(
    provider: &dyn ObservationProvider,
    clock: &dyn Clock,
    pid: i32,
    started: Duration,
    extras: &[u32],
) -> std::result::Result<(usize, bool), Box<Result>> {
    let deadline = started.checked_add(CAPTURE_CAP).unwrap_or(Duration::MAX);
    let mut captured = 0_usize;
    let mut cap_hit = false;
    for window_id in extras.iter().take(MAX_EXTRA_WINDOWS) {
        if clock.now() >= deadline {
            cap_hit = true;
            break;
        }
        let request = CaptureRequest {
            pid,
            window_id: Some(*window_id),
        };
        match provider.capture_snapshot(&request) {
            Ok(_) => captured += 1,
            Err(PlatformError::TimedOut) => {
                cap_hit = true;
                break;
            }
            Err(error) => return Err(Box::new(Result::failure(error.to_string()))),
        }
    }
    Ok((captured, cap_hit))
}

fn pagination(args: &Args, node_count: usize) -> (bool, Option<i64>) {
    let offset = args.offset.unwrap_or(OFFSET_MIN);
    let next = offset.saturating_add(args.limit);
    let count = i64::try_from(node_count).unwrap_or(i64::MAX);
    let has_more = next < count;
    (has_more, has_more.then_some(next))
}

fn serve_saved_page(
    store: &mut ObservedSnapshotStore,
    clock: &dyn Clock,
    pid: Option<i32>,
    args: &Args,
) -> Result {
    let existing = store.page_lease().cloned();
    let mut lease = existing.unwrap_or_default();
    let now = clock.now().as_secs_f64();
    let outcome = read_page(store, &mut lease, PageReadContext { pid, args, now });
    match outcome {
        Ok(page) => saved_page_result(args, pid.unwrap_or(lease.pid), page),
        Err(error) => {
            if error == PageError::Expired {
                store.set_page_lease(Some(lease));
            }
            Result::failure(error.message())
        }
    }
}

fn saved_page_result(args: &Args, pid: i32, page: Page) -> Result {
    let snapshot = page.entry.snapshot;
    let node_page = NodePage {
        offset: args.offset.unwrap_or(OFFSET_MIN),
        limit: args.limit,
    };
    let tree_text = match node_page_with_filter(
        &snapshot,
        node_page,
        args.ax_filter.as_deref(),
        None::<&fn(i64, &str)>,
    ) {
        Ok(text) => text,
        Err(error) => return Result::failure(error.to_string()),
    };
    let node_count = snapshot.node_count.max(snapshot.nodes.len());
    let (has_more, next_offset) = pagination(args, node_count);
    let snapshot_id = page.entry.id.or_else(|| args.snapshot_id.clone());
    Result {
        ok: true,
        pid,
        app_bundle: page.bundle,
        is_electron: snapshot.is_electron,
        node_count,
        truncated: snapshot.truncated || !snapshot.truncation_reasons.is_empty(),
        tree_text,
        snapshot_id,
        has_more,
        next_offset,
        has_cef: snapshot.has_cef,
        has_chromium_input_surface: false,
        recovery: None,
        error: None,
    }
}

/// Return the `get_app_state` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "additional_window_ids": {
                "items": {"type": "integer"},
                "type": "array"
            },
            "app": {"type": "string"},
            "ax_filter": {"type": "string"},
            "disable_diff": {"type": "boolean"},
            "mode": {
                "enum": ["full", "image", "ax"],
                "type": "string"
            },
            "node_delivery": {
                "enum": ["full", "incremental"],
                "type": "string",
                "default": "full"
            },
            "pid": {"type": "integer"},
            "rect": rect_schema(),
            "window_id": {"type": "integer"},
            "screenshot_detail": {
                "type": "string",
                "enum": ["standard", "high"]
            },
            "offset": {
                "type": "integer",
                "minimum": OFFSET_MIN,
                "maximum": OFFSET_MAX
            },
            "limit": {
                "type": "integer",
                "minimum": LIMIT_MIN,
                "maximum": LIMIT_MAX,
                "default": LIMIT_DEFAULT
            },
            "snapshot_id": {"type": "string"},
            "view": {
                "type": "string",
                "enum": ["compact", "interactive"],
                "default": "compact"
            }
        },
        "type": "object"
    })
}

#[cfg(test)]
mod tests;
