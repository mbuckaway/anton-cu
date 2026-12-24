// SPDX-License-Identifier: LicenseRef-Proprietary

//! The live `tools/list` description strings for the 21 frozen tools.
//!
//! The byte oracle is `fixtures/kimicu-0.7.10/tools/schema-descriptions.json`.
//! The committed artifact descriptions are mojibake (F-5), so this table never
//! copies them.

/// The tool descriptions in wire order.
pub const DESCRIPTIONS: [(&str, &str); 21] = [
    (
        "list_apps",
        r#"List targetable apps (name, bundle_id, pid, is_running). Prefer running_only=true to locate an open app: returns a smaller list and skips installed-app discovery. Omitted/false also includes installed user-facing apps (pid=0 means not running), excluding internal helpers, background services and invalid registrations. Standalone menu-bar apps and system utilities are retained. Set include_usage=true to add read-only Spotlight last_used_date/use_count when available; omitted/false preserves the old payload and never reads usage metadata. Also set sort_by_usage=true to sort by use_count descending, then last_used_date descending, with missing metadata last; it requires include_usage=true and does not change default ordering. This list does not inspect application frameworks or return framework-type flags; use get_app_state for the selected app to obtain is_electron, has_cef and has_chromium_input_surface."#,
    ),
    (
        "list_windows",
        r#"List targetable on-screen windows, including window ids and titles, optionally filtered by app or pid."#,
    ),
    (
        "get_window",
        r#"Resolve a Window2 window handle to its current app, pid, id, and title. Returns an error when the window has closed."#,
    ),
    (
        "launch_app",
        r#"Launch or reuse an installed app through LaunchServices with activates=false and allowsRunningApplicationSubstitution=false. Set wait_for_window=true for a bounded primary-window readiness check (default 5000ms, 50ms polling) and optional window_ready/window_id/reused_existing fields. Launch success and window readiness are separate; timeout returns ok:true with window_ready:false. foreground_changed is measured rather than assumed. Other tools never use this readiness wait implicitly."#,
    ),
    (
        "get_app_state",
        concat!(
            r#"Convergent Accessibility tree by default, with optional screenshots for an app scoped to its primary window. Requires app or pid. Omitted mode defaults to ax and returns only AX text; mode=full explicitly returns AX text plus a screenshot; mode=image returns only a screenshot. Other windows are listed under `windows:` in full/ax output — pass window_id to inspect one. AX text usually shows one element per line; consecutive plain text, text-only table rows and the closed menu bar may share a rendered line while retaining action indexes. A line break inside UI text is shown as the two characters \n. AX observations also return bounded structured `nodes` for clients to query without parsing the display text. Caches the snapshot for index-based actions when AX is included. Output includes is_electron, has_cef, and has_chromium_input_surface so callers can route around Chromium-like input surfaces. Optional AX pagination: mode=ax with offset=0 (or limit) captures on"#,
            r#"e bounded historical tree without the compact fanout/offscreen pruning. Continue with returned snapshot_id and next_offset; pages never re-sample AX or replace action indexes. has_more only describes saved nodes, not completeness of the app AX tree. The truncated flag reports capture/filter choices that can omit task content; closed-menu probing alone does not set it. `view` selects compact (default) or interactive presentation (action targets and labels with structured nodes unchanged). Complete recovery remains explicit AX pagination with mode=ax and offset=0; it is unrelated to screenshots or disable_diff. Saved pages expire after 60 seconds or replacement by another AX observation. Each AX observation returns a fresh snapshot_id; pass it with index-based actions (it is separate from screenshot_id and diff revision). In ax-only output (no image attached), bbox `@x,y w×h` values are window-local points (origin = window top-left, 1:1 points — NOT screenshot pixels; the ratio depends o"#,
            r#"n screenshot scaling). Do NOT feed them to click/scroll/drag x,y — those resolve as screenshot pixels against the most recent image observation's anchor (error if none). Use index-based actions, or re-observe with mode:"full"/"image" to get pixel coordinates."#,
        ),
    ),
    (
        "get_window_state",
        r#"Capture a selected window by window_id. Defaults to a screenshot; set include_text=true for AX text, or both for the combined state. Its AX output follows the get_app_state coordinate and snapshot_id rules; see that tool's description."#,
    ),
    (
        "activate_window",
        r#"Explicitly bring a selected app/window to the foreground. Use only when a task requires visible interaction."#,
    ),
    (
        "click",
        r#"Click by snapshot index (from get_app_state) or by screenshot-pixel coordinates. Requires app or pid. Uses background targeted input. Foreground recovery is opt-in: it is attempted only when allow_foreground_fallback=true and service policy permits it; an omitted field stays background-only. A delivered click with an unobserved effect is never automatically repeated. It never uses a HID tap or moves the real pointer. mouse_button/button can be left (default), right, or middle."#,
    ),
    (
        "type_text",
        r#"Type Unicode text into an app. Requires app or pid. Pass index (snapshot index) or x,y (screenshot pixels) to target an input. Omit index/x,y to inject into the target app's current focus. Uses background input first; verified recovery may reconstruct the complete field through AX. A failed recovery does not clear the field or automatically activate the app; inspect partial input before retrying. Cursor-safe with no HID or real-pointer movement. Use clear+submit to replace-and-send in one call. Some renderer inputs expose no AX text readback; completed event posting then returns ok:true, verified:false, effect:"unverifiable", verification_required:"screenshot". No pixel-diff success/failure detection or pixel-based input cooldown is used. Re-observe the intended field before claiming success or deciding on another write; do not retry blindly. Automatic submit is skipped when this coordinate input cannot verify text adoption."#,
    ),
    (
        "paste",
        r#"Paste once into the target app's current focus without activating the system foreground. An explicit window_id overrides the observed keyboard window. Delivery does not verify content or formatting; observe before dependent actions or retries. Restores the clipboard after input settles while preserving newer user copies. If completion is uncertain, reports retained temporary contents."#,
    ),
    (
        "press_key",
        r#"Press a key or chord (xdotool-style DSL, e.g. "return", "cmd+a", "cmd+shift+t"). Whitespace separates a batch pressed in order ("cmd+a backspace"); spell the space key as "space". Cmd chords that match a native app's menu command (cmd+w, cmd+1, cmd+q…) are performed by pressing that menu item directly — background key events never reach the macOS menu key layer — so they really execute now; on macOS text controls, "ctrl+a" also uses a verified Select All compatibility path when a text target is focused; apps without an AX text target keep native Control+A behavior. Requires app or pid. Focus must be on the target. Cursor-safe; background."#,
    ),
    (
        "scroll",
        r#"Scroll by snapshot index or screenshot-pixel point. Requires app or pid. Prefer page: 1 to scroll up one page, page: -1 down, page: 3 three pages. Legacy dy/dx are still accepted for line-style wheel compatibility. Cursor-safe. Returns ok:false when no movement is detected or the target is already at the end."#,
    ),
    (
        "set_value",
        r#"Set the value on the element at snapshot index (from get_app_state). Requires app or pid. Native controls use AXValue. Electron/Web text controls use a no-raise background replacement path so existing content is cleared instead of appended; it never moves the real cursor; background-only delivery is the default, including AX-focus and editing-command fallbacks for covered windows. Some fields cannot confirm delivery: check verified and verification_required before retrying. Numeric controls (slider/stepper) accept a numeric string, e.g. "42". autosubmit=true on an AXSearchField additionally submits the field with a background Return after the write verifies."#,
    ),
    (
        "perform_secondary_action",
        r#"Perform an element's secondary AX action (default AXShowMenu) at snapshot index. Requires app or pid."#,
    ),
    (
        "select_text",
        r#"Select text in the text element at snapshot index. Requires app or pid. Use start+length for exact offsets, or text (with optional prefix/suffix to disambiguate) to select by visible content. selection can be text (default), cursor_before, or cursor_after. Content selections echo selected_text."#,
    ),
    (
        "drag",
        r#"Drag from (from_x,from_y) to (to_x,to_y) in screenshot pixels (from get_app_state). Requires app or pid. Cursor-safe; unreliable on Chromium. hold_ms sets a press-and-hold after mouse-down before the move starts (timeline editors use it to tell clip-move from marquee selection); step_ms sets the gap between interpolated move points. A drag starting in a native window's title bar moves the window via a verified AXPosition write (synthetic events cannot engage the WindowServer move session)."#,
    ),
    (
        "drag_paths",
        r#"Batched multi-path drag in one call. Requires app or pid. Each path is a stroke: points are screenshot pixels (same convention as drag); a dab is a 2-point path ([x,y] → [x+1,y]); each stroke visits every supplied point in order with one mouse-down and one mouse-up. steps is the total interpolation budget, increased when needed to preserve all waypoints. Intermediate waypoints dwell for at least 35ms to resist event coalescing; two-point timing is unchanged. Returns {ok, results:[bool...], delivered, total, ms, cursor_in_window?}. Real-cursor guard: by default the batch is refused up front or aborted mid-flight when the user's real cursor moves inside the target window or a real button is pressed there (posted strokes are not rolled back; resume from the first false entry). abort_if_cursor_in_window=false opts out per call."#,
    ),
    (
        "subscribe_system_state",
        r#"Start or idempotently reuse a read-only system state subscription. Omit app/pid to observe frontmost changes; supply one to add focus, window, menu/panel and process-liveness evidence for that app. Returns a subscription_id and the latest state. Notifications retain only the newest reason/revision, never screen contents or text values. Use get_system_state to poll and unsubscribe_system_state to stop."#,
    ),
    (
        "get_system_state",
        r#"Read the latest snapshot for a system state subscription owned by this observation context and connection. No event history or text values are returned."#,
    ),
    (
        "unsubscribe_system_state",
        r#"Stop a system state subscription owned by this observation context and connection. The underlying shared observer stops after its last subscriber leaves."#,
    ),
    (
        "debug_tap",
        r#"DEBUG: start an annotated-session event tap on a pid inside the service for N seconds (default 30), logging every event delivered to that pid to /tmp/kimicu-pidtap-<pid>.log. Read-only."#,
    ),
];

/// Return the live description for `name`, when the tool is known.
#[must_use]
pub fn lookup(name: &str) -> Option<&'static str> {
    DESCRIPTIONS
        .iter()
        .find(|(tool, _)| *tool == name)
        .map(|(_, description)| *description)
}
