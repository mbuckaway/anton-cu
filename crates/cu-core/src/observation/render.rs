// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pure observation formatter over a captured accessibility snapshot.
//!
//! The renderer performs no accessibility read, screen capture, timer or I/O.
//! Its byte layout follows `docs/re/notes/render-app-state-behavior.md` and
//! `docs/re/notes/render-node-page.md`.

use std::fmt;

use crate::observation::bounds::MAX_DEPTH;
use crate::observation::snapshot::{AxNode, AxSnapshot, Bounds, WindowInfo};
use crate::tools::get_app_state::View;

/// The 40-byte absent-screenshot line.
const SCREENSHOT_NONE_LINE: &str = "- screenshot: none — no image attached";

/// The 161-byte window-local coordinate legend.
const WINDOW_POINT_LEGEND: &str = "- coords: bbox `@x,y w×h` are WINDOW-LOCAL POINTS, not screenshot pixels — do NOT feed to click/scroll/drag x,y (usage rules in the get_app_state description)";

/// The 112-byte screenshot-pixel coordinate legend.
const SCREENSHOT_PIXEL_LEGEND: &str = "- coords: bbox `@x,y w×h` and click/scroll/drag x,y are screenshot pixels (origin = top-left of the screenshot)";

/// The 108-byte interactive-view note line.
pub const INTERACTIVE_VIEW_NOTE: &str = "- view: interactive (action targets and their labels; structured nodes retain the current observation scope)";

/// Hold the optional renderer inputs supplied by the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOptions<'a> {
    /// The bundle or application identifier; trimmed, with `App` fallback.
    pub bundle_id: Option<&'a str>,
    /// The window title, emitted only when non-empty.
    pub window_title: Option<&'a str>,
    /// The case-insensitive substring filter over rendered node lines.
    pub ax_filter: Option<&'a str>,
    /// The AX presentation view.
    pub view: View,
}

/// Select one node page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodePage {
    /// The zero-based raw-node offset.
    pub offset: i64,
    /// The maximum number of raw nodes in the page.
    pub limit: i64,
}

/// Receive each rendered node index and line in slice order.
pub type NodeLineCallback<'a> = &'a dyn Fn(i64, &str);

/// Report a negative node-page argument that Swift traps on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    /// The offset is negative.
    NegativeOffset,
    /// The limit is negative.
    NegativeLimit,
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeOffset => formatter.write_str("offset must not be negative"),
            Self::NegativeLimit => formatter.write_str("limit must not be negative"),
        }
    }
}

impl std::error::Error for RenderError {}

/// Return the trimmed application name, with the `App` fallback.
fn display_name(bundle_id: Option<&str>) -> &str {
    let Some(trimmed) = bundle_id.map(str::trim) else {
        return "App";
    };
    if trimmed.is_empty() {
        return "App";
    }
    trimmed
}

/// Return the header line for `bundle_id`.
#[must_use]
pub fn header(bundle_id: Option<&str>) -> String {
    let name = display_name(bundle_id);
    format!("# {name} App State")
}

/// Return every rendered line after the header.
#[must_use]
pub fn body(snapshot: &AxSnapshot, options: RenderOptions<'_>) -> Vec<String> {
    let mut lines = Vec::with_capacity(snapshot.nodes.len() + snapshot.windows.len() + 16);
    push_identity(&mut lines, snapshot, options);
    push_surface_and_flags(&mut lines, snapshot);
    push_bounds_and_screenshot(&mut lines, snapshot);
    push_windows(&mut lines, snapshot);
    push_tree(&mut lines, snapshot, options);
    lines
}

/// Render the full app-state text for `snapshot`.
#[must_use]
pub fn render_app_state(snapshot: &AxSnapshot, options: RenderOptions<'_>) -> String {
    let mut lines = Vec::with_capacity(snapshot.nodes.len() + 24);
    lines.push(header(options.bundle_id));
    lines.extend(body(snapshot, options));
    lines.join("\n")
}

/// Return the page text for `snapshot` and `page`, invoking `on_node_line` per node.
///
/// # Errors
///
/// Return [`RenderError::NegativeOffset`] or [`RenderError::NegativeLimit`] when
/// the page carries a negative value, matching the Swift trap condition.
pub fn node_page<F>(
    snapshot: &AxSnapshot,
    page: NodePage,
    on_node_line: Option<&F>,
) -> Result<String, RenderError>
where
    F: Fn(i64, &str) + ?Sized,
{
    node_page_with_filter(snapshot, page, None, on_node_line)
}

/// Return the page text for `snapshot` and `page`, keeping only lines that
/// contain `ax_filter` case-insensitively.
///
/// The page offset and limit select raw nodes before the filter runs, matching
/// the recovered schema rule that `limit` applies before `ax_filter`.
///
/// # Errors
///
/// Return [`RenderError::NegativeOffset`] or [`RenderError::NegativeLimit`] when
/// the page carries a negative value, matching the Swift trap condition.
pub fn node_page_with_filter<F>(
    snapshot: &AxSnapshot,
    page: NodePage,
    ax_filter: Option<&str>,
    on_node_line: Option<&F>,
) -> Result<String, RenderError>
where
    F: Fn(i64, &str) + ?Sized,
{
    if page.offset < 0 {
        return Err(RenderError::NegativeOffset);
    }
    if page.limit < 0 {
        return Err(RenderError::NegativeLimit);
    }
    let offset = usize::try_from(page.offset).unwrap_or(usize::MAX);
    let limit = usize::try_from(page.limit).unwrap_or(0);
    if limit == 0 {
        return Ok(String::new());
    }
    let filter = normalized_filter(ax_filter);
    let mut output = String::with_capacity(snapshot.nodes.len().min(limit).saturating_mul(32));
    let mut line = String::with_capacity(64);
    let mut written = 0_usize;
    for node in snapshot.nodes.iter().skip(offset).take(limit) {
        line.clear();
        write_node_line(&mut line, node);
        if !line_matches_filter(&line, filter.as_deref()) {
            continue;
        }
        if let Some(callback) = on_node_line {
            callback(node.index, &line);
        }
        if written > 0 {
            output.push('\n');
        }
        output.push_str(&line);
        written += 1;
    }
    Ok(output)
}

/// Replace every newline-class character with the two bytes `\` and `n`.
#[must_use]
pub fn escape_line_breaks(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    push_escaped_line_breaks(&mut escaped, text);
    escaped
}

fn push_escaped_line_breaks(escaped: &mut String, text: &str) {
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if is_newline_class(character) {
            if character == '\r' && characters.peek() == Some(&'\n') {
                characters.next();
            }
            escaped.push('\\');
            escaped.push('n');
        } else {
            escaped.push(character);
        }
    }
}

fn is_newline_class(character: char) -> bool {
    matches!(
        character,
        '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

fn push_identity(lines: &mut Vec<String>, snapshot: &AxSnapshot, options: RenderOptions<'_>) {
    lines.push(format!("- app: {}", display_name(options.bundle_id)));
    if let Some(raw) = options.bundle_id {
        if !raw.is_empty() {
            lines.push(format!("- bundle_id: {raw}"));
        }
    }
    lines.push(format!("- pid: {}", snapshot.pid));
    if let Some(title) = options.window_title {
        if !title.is_empty() {
            lines.push(format!("- window_title: {title}"));
        }
    }
}

fn push_surface_and_flags(lines: &mut Vec<String>, snapshot: &AxSnapshot) {
    let surface = &snapshot.active_surface;
    lines.push(format!("- active_surface: {}", surface.kind));
    if let Some(title) = surface.title.as_deref() {
        if !title.is_empty() {
            lines.push(format!("- active_surface_title: {title}"));
        }
    }
    if let Some(parent) = surface.parent_window_id {
        lines.push(format!("- parent_window_id: {parent}"));
    }
    lines.push(format!("- is_modal: {}", surface.is_modal));
    lines.push(format!("- element_count: {}", snapshot.element_count));
    lines.push(format!("- is_electron: {}", snapshot.is_electron));
    if snapshot.has_cef {
        lines.push("- has_cef: true".to_owned());
    }
    push_truncation(lines, snapshot);
}

fn push_truncation(lines: &mut Vec<String>, snapshot: &AxSnapshot) {
    if snapshot.truncation_reasons.is_empty() {
        lines.push("- truncated: false".to_owned());
        return;
    }
    let labels = snapshot.truncation_reasons.labels().join(", ");
    lines.push(format!("- truncated: true [{labels}]"));
}

fn push_bounds_and_screenshot(lines: &mut Vec<String>, snapshot: &AxSnapshot) {
    if let Some(bounds) = snapshot.captured_bounds {
        let label = if snapshot.screenshot.is_some() {
            "captured_bounds"
        } else {
            "window_bounds"
        };
        lines.push(format_bounds(label, bounds));
    }
    if let Some(dimensions) = snapshot.screenshot {
        lines.push(format!(
            "- screenshot: {}×{} px",
            dimensions.width, dimensions.height
        ));
        lines.push(SCREENSHOT_PIXEL_LEGEND.to_owned());
    } else {
        lines.push(SCREENSHOT_NONE_LINE.to_owned());
        lines.push(WINDOW_POINT_LEGEND.to_owned());
    }
}

fn format_bounds(label: &str, bounds: Bounds) -> String {
    format!(
        "- {label}: x={} y={} w={} h={} (screen points)",
        truncated_int(bounds.x),
        truncated_int(bounds.y),
        truncated_int(bounds.width),
        truncated_int(bounds.height),
    )
}

fn truncated_int(value: f64) -> String {
    let truncated = value.trunc();
    if truncated == 0.0 {
        return "0".to_owned();
    }
    truncated.to_string()
}

fn push_windows(lines: &mut Vec<String>, snapshot: &AxSnapshot) {
    if snapshot.windows.len() < 2 {
        return;
    }
    lines.push(format!(
        "- windows: {} (tree scoped to primary; others via window_id)",
        snapshot.windows.len()
    ));
    for window in &snapshot.windows {
        lines.push(format_window(window));
    }
}

fn format_window(window: &WindowInfo) -> String {
    let title = if window.title.is_empty() {
        "(untitled)"
    } else {
        window.title.as_str()
    };
    let role: &str = window.role.as_str();
    let prefix = format!("  - [{role}] window_id={} \"{title}\"", window.window_id);
    match window.frame {
        Some(frame) => format!("{prefix}{}", format_window_frame(frame)),
        None => prefix,
    }
}

fn format_window_frame(frame: Bounds) -> String {
    format!(
        " @{},{} {}×{}",
        truncated_int(frame.x),
        truncated_int(frame.y),
        truncated_int(frame.width),
        truncated_int(frame.height),
    )
}

fn push_tree(lines: &mut Vec<String>, snapshot: &AxSnapshot, options: RenderOptions<'_>) {
    if options.view == View::Interactive {
        lines.push(INTERACTIVE_VIEW_NOTE.to_owned());
    }
    lines.push("```text".to_owned());
    let filter = normalized_filter(options.ax_filter);
    for node in &snapshot.nodes {
        let line = node_line(node);
        if line_matches_filter(&line, filter.as_deref()) {
            lines.push(line);
        }
    }
    lines.push("```".to_owned());
}

fn normalized_filter(ax_filter: Option<&str>) -> Option<String> {
    let trimmed = ax_filter?.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn line_matches_filter(line: &str, filter: Option<&str>) -> bool {
    filter.is_none_or(|needle| contains_ascii_case_insensitive(line, needle))
}

/// Return whether `haystack` contains `needle`, folding ASCII case only.
fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return true;
    }
    haystack.len() >= needle.len()
        && haystack.windows(needle.len()).any(|window| {
            window
                .iter()
                .zip(needle)
                .all(|(left, right)| left.eq_ignore_ascii_case(right))
        })
}

fn node_line(node: &AxNode) -> String {
    let depth = node.depth.min(MAX_DEPTH);
    let capacity = depth
        .saturating_mul(2)
        .saturating_add(2)
        .saturating_add(node.description.len());
    let mut line = String::with_capacity(capacity);
    write_node_line(&mut line, node);
    line
}

fn write_node_line(line: &mut String, node: &AxNode) {
    let depth = node.depth.min(MAX_DEPTH);
    for _ in 0..depth {
        line.push_str("  ");
    }
    line.push_str("- ");
    push_escaped_line_breaks(line, &node.description);
}

#[cfg(test)]
mod tests;
