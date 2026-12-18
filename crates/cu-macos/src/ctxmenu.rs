// SPDX-License-Identifier: LicenseRef-Proprietary

//! The annotated-session listen-only tap and the macOS context-menu recovery
//! seams (RE4 RT46).
//!
//! The tap uses the recovered annotated-session listen-only constants
//! (`CGEventTapCreate(2, 0, 1, 1 << 21)`), accepts only the annotated-session
//! event type `0x15` with field `0x40 == 0xf102`, field `0x49 == pid` and a
//! non-zero field `0x47` window id, and never posts an event. All raw C calls
//! and pointer operations stay in the single `ffi` module; this module holds
//! safe logic and typed degradation only.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::context_menu::{
    ContextMenuHost, ContextMenuStateMachine, CursorPoint, ProcessIdentity, TapSource,
};
use objc2_app_kit::{NSRunningApplication, NSWorkspace};

use crate::ffi::RawCgWindowInfo;
use crate::skylight::Skylight;

/// The annotated-session tap location (`kCGAnnotatedSessionEventTap`).
pub const TAP_LOCATION: u32 = 2;

/// The tail-append tap placement (`kCGTailAppendEventTap`).
pub const TAP_PLACEMENT: u32 = 0;

/// The listen-only tap option (`kCGEventTapOptionListenOnly`).
pub const TAP_OPTION_LISTEN_ONLY: u32 = 1;

/// The event mask for the annotated-session event class (`1 << 21`).
pub const TAP_EVENTS_OF_INTEREST: u64 = 1 << 21;

/// The accepted annotated-session event type.
pub const TAP_EVENT_TYPE: u32 = 0x15;

/// The CoreGraphics event field carrying the session tag.
pub const TAP_FIELD_SESSION: u32 = 0x40;

/// The required session tag value in field 0x40.
pub const TAP_SESSION_MAGIC: i64 = 0xf102;

/// The CoreGraphics event field carrying the window id.
pub const TAP_FIELD_WINDOW: u32 = 0x47;

/// The CoreGraphics event field carrying the target pid.
pub const TAP_FIELD_PID: u32 = 0x49;

/// Hold the three event fields and type read from one tap callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapEvent {
    /// The event type from the tap callback.
    pub event_type: u32,
    /// The integer value of event field 0x40.
    pub field_40: i64,
    /// The integer value of event field 0x49.
    pub field_49: i64,
    /// The integer value of event field 0x47.
    pub field_47: i64,
}

/// Return true when `event` matches the exact annotated-session filter.
#[must_use]
pub fn accepts_tap_event(event: TapEvent, pid: i32) -> bool {
    event.event_type == TAP_EVENT_TYPE
        && event.field_40 == TAP_SESSION_MAGIC
        && event.field_49 == i64::from(pid)
        && event.field_47 != 0
}

/// Return the accepted window token for `event`, when it matches `pid`.
#[must_use]
pub(crate) fn accepted_window(event: TapEvent, pid: i32) -> Option<u32> {
    if accepts_tap_event(event, pid) {
        u32::try_from(event.field_47).ok()
    } else {
        None
    }
}

/// Hold the exact arguments of one tap creation call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapRequest {
    /// The tap location.
    pub location: u32,
    /// The tap placement.
    pub placement: u32,
    /// The tap options.
    pub options: u32,
    /// The event interest mask.
    pub events_of_interest: u64,
}

impl TapRequest {
    /// Return the recovered annotated-session listen-only request.
    #[must_use]
    pub const fn annotated_session_listen_only() -> Self {
        Self {
            location: TAP_LOCATION,
            placement: TAP_PLACEMENT,
            options: TAP_OPTION_LISTEN_ONLY,
            events_of_interest: TAP_EVENTS_OF_INTEREST,
        }
    }
}

/// Report a typed tap installation degradation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapError {
    /// CoreGraphics returned no tap handle.
    Unavailable,
}

impl fmt::Display for TapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("menu-recovery tap unavailable"),
        }
    }
}

impl std::error::Error for TapError {}

impl From<TapError> for ToolFailure {
    fn from(error: TapError) -> Self {
        ToolFailure::preflight(error.to_string())
    }
}

type TapSink = Arc<dyn Fn(Option<u32>) + Send + Sync>;
type TapCreatorFn =
    dyn Fn(i32, &TapRequest, TapSink) -> Result<Box<dyn Send>, TapError> + Send + Sync;

/// Lock the pending accepted-window token.
///
/// # Panics
///
/// Panic when a panic poisoned the lock; a poisoned lock is a bug.
#[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
fn lock_pending(pending: &Mutex<Option<u32>>) -> MutexGuard<'_, Option<u32>> {
    pending.lock().expect("a poisoned lock is a bug")
}

/// Lock the installed-tap handle.
///
/// # Panics
///
/// Panic when a panic poisoned the lock; a poisoned lock is a bug.
#[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
fn lock_handle(handle: &Mutex<Option<Box<dyn Send>>>) -> MutexGuard<'_, Option<Box<dyn Send>>> {
    handle.lock().expect("a poisoned lock is a bug")
}

/// The macOS listen-only tap source behind the core recovery seam.
pub struct MacContextMenuTap {
    creator: Arc<TapCreatorFn>,
    handle: Mutex<Option<Box<dyn Send>>>,
    pending: Arc<Mutex<Option<u32>>>,
}

impl fmt::Debug for MacContextMenuTap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacContextMenuTap")
            .finish_non_exhaustive()
    }
}

impl MacContextMenuTap {
    /// Build the tap source over the live CoreGraphics tap binding.
    #[must_use]
    pub fn system() -> Self {
        Self::with_creator(system_create_tap)
    }

    pub(crate) fn with_creator<F>(creator: F) -> Self
    where
        F: Fn(i32, &TapRequest, TapSink) -> Result<Box<dyn Send>, TapError> + Send + Sync + 'static,
    {
        Self {
            creator: Arc::new(creator),
            handle: Mutex::new(None),
            pending: Arc::new(Mutex::new(None)),
        }
    }

    fn sink(pending: &Arc<Mutex<Option<u32>>>) -> TapSink {
        let pending = Arc::clone(pending);
        Arc::new(move |window| {
            if let Some(window) = window {
                *lock_pending(&pending) = Some(window);
            }
        })
    }

    /// Return the last accepted window token, when present.
    #[must_use]
    pub fn pending_token(&self) -> Option<u32> {
        *lock_pending(&self.pending)
    }
}

impl TapSource for MacContextMenuTap {
    fn install(&self, pid: i32) -> Result<(), ToolFailure> {
        let mut handle = lock_handle(&self.handle);
        if handle.is_some() {
            return Ok(());
        }
        let request = TapRequest::annotated_session_listen_only();
        let sink = Self::sink(&self.pending);
        let created = (self.creator)(pid, &request, sink).map_err(ToolFailure::from)?;
        *handle = Some(created);
        Ok(())
    }

    fn uninstall(&self) {
        let mut handle = lock_handle(&self.handle);
        let _ = handle.take();
    }

    fn accepted_token(&self) -> Option<u32> {
        self.pending_token()
    }
}

fn system_create_tap(
    pid: i32,
    request: &TapRequest,
    sink: TapSink,
) -> Result<Box<dyn Send>, TapError> {
    let handle =
        crate::ffi::create_session_tap(pid, *request, sink).ok_or(TapError::Unavailable)?;
    Ok(Box::new(handle))
}

/// Convert the running-app parts into a process identity, rejecting a
/// terminated process or a missing launch date.
#[must_use]
pub(crate) fn process_identity_from(
    pid: i32,
    terminated: bool,
    launch_date: Option<f64>,
) -> Option<ProcessIdentity> {
    if terminated {
        return None;
    }
    let launch = launch_date?;
    Some(ProcessIdentity {
        pid,
        launch_date: launch.to_bits(),
    })
}

/// Map the on-screen CGWindow records to the layer-zero front-to-back order.
#[must_use]
pub(crate) fn window_order_from(windows: &[RawCgWindowInfo]) -> Vec<u32> {
    windows
        .iter()
        .filter(|window| window.layer == Some(0))
        .filter_map(|window| window.window_number)
        .filter_map(|number| u32::try_from(number).ok())
        .collect()
}

type SpiFn = dyn Fn() -> bool + Send + Sync;
type RunningFn = dyn Fn(i32) -> Option<ProcessIdentity> + Send + Sync;
type FrontFn = dyn Fn() -> Option<ProcessIdentity> + Send + Sync;
type FocusedFn = dyn Fn(i32) -> Option<u32> + Send + Sync;
type CursorFn = dyn Fn() -> Option<CursorPoint> + Send + Sync;
type ButtonFn = dyn Fn() -> bool + Send + Sync;
type OwnerFn = dyn Fn(u32) -> Option<i32> + Send + Sync;
type OrderFn = dyn Fn() -> Vec<u32> + Send + Sync;
type ClickFn = dyn Fn() -> [u32; 3] + Send + Sync;

/// Hold the injected observations that back [`SystemContextMenuHost`].
#[derive(Clone)]
pub(crate) struct ContextMenuSeams {
    pub(crate) spi_available: Arc<SpiFn>,
    pub(crate) running_identity: Arc<RunningFn>,
    pub(crate) frontmost_identity: Arc<FrontFn>,
    pub(crate) focused_window_id: Arc<FocusedFn>,
    pub(crate) cursor_position: Arc<CursorFn>,
    pub(crate) any_mouse_button_down: Arc<ButtonFn>,
    pub(crate) window_owner: Arc<OwnerFn>,
    pub(crate) on_screen_order: Arc<OrderFn>,
    pub(crate) click_counters: Arc<ClickFn>,
}

/// The macOS context-menu host behind the core recovery seam.
#[derive(Clone)]
pub struct SystemContextMenuHost {
    seams: ContextMenuSeams,
}

impl fmt::Debug for SystemContextMenuHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemContextMenuHost")
            .finish_non_exhaustive()
    }
}

impl SystemContextMenuHost {
    /// Build the host wired to the live macOS observations.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_seams(seams: ContextMenuSeams) -> Self {
        Self { seams }
    }
}

impl ContextMenuHost for SystemContextMenuHost {
    fn spi_available(&self) -> bool {
        (self.seams.spi_available)()
    }

    fn running_identity(&self, pid: i32) -> Option<ProcessIdentity> {
        (self.seams.running_identity)(pid)
    }

    fn frontmost_identity(&self) -> Option<ProcessIdentity> {
        (self.seams.frontmost_identity)()
    }

    fn focused_window_id(&self, pid: i32) -> Option<u32> {
        (self.seams.focused_window_id)(pid)
    }

    fn cursor_position(&self) -> Option<CursorPoint> {
        (self.seams.cursor_position)()
    }

    fn any_mouse_button_down(&self) -> bool {
        (self.seams.any_mouse_button_down)()
    }

    fn window_owner(&self, window_id: u32) -> Option<i32> {
        (self.seams.window_owner)(window_id)
    }

    fn on_screen_order(&self) -> Vec<u32> {
        (self.seams.on_screen_order)()
    }

    fn click_counters(&self) -> [u32; 3] {
        (self.seams.click_counters)()
    }
}

fn system_seams() -> ContextMenuSeams {
    ContextMenuSeams {
        spi_available: Arc::new(system_spi_available),
        running_identity: Arc::new(system_running_identity),
        frontmost_identity: Arc::new(system_frontmost_identity),
        focused_window_id: Arc::new(system_focused_window_id),
        cursor_position: Arc::new(system_cursor_position),
        any_mouse_button_down: Arc::new(system_any_mouse_button_down),
        window_owner: Arc::new(system_window_owner),
        on_screen_order: Arc::new(system_on_screen_order),
        click_counters: Arc::new(system_click_counters),
    }
}

fn system_spi_available() -> bool {
    static BUNDLE: OnceLock<Skylight> = OnceLock::new();
    BUNDLE
        .get_or_init(Skylight::new)
        .can_release_temporary_key_focus()
}

fn system_running_identity(pid: i32) -> Option<ProcessIdentity> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    process_identity_from(
        pid,
        app.isTerminated(),
        app.launchDate().map(|date| date.timeIntervalSince1970()),
    )
}

fn system_frontmost_identity() -> Option<ProcessIdentity> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    process_identity_from(
        app.processIdentifier(),
        app.isTerminated(),
        app.launchDate().map(|date| date.timeIntervalSince1970()),
    )
}

fn system_focused_window_id(pid: i32) -> Option<u32> {
    let app = crate::ffi::create_application(pid).ok()?;
    crate::ffi::set_messaging_timeout(&app, 0.1).ok()?;
    let window = crate::ffi::copy_attribute_elements(&app, "AXFocusedWindow")
        .ok()?
        .into_iter()
        .next()?;
    crate::ffi::element_window_id(&window).ok()
}

fn system_cursor_position() -> Option<CursorPoint> {
    let (x, y) = crate::ffi::cursor_point()?;
    Some(CursorPoint { x, y })
}

fn system_any_mouse_button_down() -> bool {
    crate::ffi::any_mouse_button_down()
}

fn system_window_owner(window_id: u32) -> Option<i32> {
    crate::ffi::window_owner(window_id)
}

fn system_on_screen_order() -> Vec<u32> {
    crate::ffi::copy_on_screen_windows()
        .map_or_else(|_| Vec::new(), |windows| window_order_from(&windows))
}

fn system_click_counters() -> [u32; 3] {
    crate::ffi::click_counters()
}

/// The live monotonic clock used by the recovery state machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }
}

/// The live context-menu recovery state machine behind the RT42 seam.
pub type MacContextMenuRecovery =
    ContextMenuStateMachine<SystemClock, SystemContextMenuHost, MacContextMenuTap>;

/// Build the live context-menu recovery state machine.
#[must_use]
pub fn system_recovery() -> MacContextMenuRecovery {
    ContextMenuStateMachine::new(
        SystemClock,
        SystemContextMenuHost::system(),
        MacContextMenuTap::system(),
    )
}

#[cfg(test)]
mod tests;
