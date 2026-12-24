// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `debug_tap` host (RE10 RT97).
//!
//! Installs a session listen-only `CGEventTapCreate(1, 0, 1, mask)` tap per
//! pid, logs one line per event to `/tmp/kimicu-pidtap-<pid>.log` and stops
//! the tap after the requested duration. The event callback formats into a
//! fixed stack buffer, so it allocates nothing and never unwraps. No global
//! post, low-level HID call or cursor warp exists here.

use std::collections::HashMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cu_core::input::debug_tap::{DebugTapError, DebugTapHost};

use crate::ffi::{
    self, CG_EVENT_TAP_DISABLED_BY_TIMEOUT, CG_EVENT_TAP_DISABLED_BY_USER_INPUT, DebugTapEvent,
    DebugTapSink,
};

/// The CoreGraphics event type that the tap mask skips.
const SKIP_EVENT_TYPE: u8 = 0x40;

/// The event types that take the keyboard log form (`keyDown`..`flagsChanged`).
const KEY_EVENT_TYPES: [u32; 3] = [10, 11, 12];

/// The annotation written when user-input protection disables the tap.
const ANNOTATION_USER_INPUT: &str = "event_tap_disabled_by_user_input";

/// The annotation written when a callback timeout disables the tap.
const ANNOTATION_TIMEOUT: &str = "event_tap_disabled_by_timeout";

/// The fixed capacity of one formatted log line in bytes.
const LINE_CAPACITY: usize = 256;

/// The prefix of the per-pid log path.
const LOG_PREFIX: &str = "/tmp/kimicu-pidtap-";

/// The owner-only mode of one tap log file.
const LOG_FILE_MODE: u32 = 0o600;

/// Build the CoreGraphics event mask from an event type list.
///
/// Event type `0x40` and every type above it are skipped, matching the
/// source guard.
#[must_use]
pub(crate) fn cg_event_mask(event_types: &[u8]) -> u64 {
    let mut mask = 0_u64;
    for event_type in event_types {
        if *event_type < SKIP_EVENT_TYPE {
            mask |= 1_u64 << *event_type;
        }
    }
    mask
}

/// Return the per-pid log path `/tmp/kimicu-pidtap-<pid>.log`.
#[must_use]
pub(crate) fn log_path(pid: i32) -> PathBuf {
    PathBuf::from(format!("{LOG_PREFIX}{pid}.log"))
}

/// Format one tap event as one log line.
fn format_event_line(
    event: &DebugTapEvent,
    epoch_seconds: f64,
    out: &mut impl fmt::Write,
) -> fmt::Result {
    match event.event_type {
        CG_EVENT_TAP_DISABLED_BY_USER_INPUT => {
            writeln!(out, "[{epoch_seconds:.3}] {ANNOTATION_USER_INPUT}")
        }
        CG_EVENT_TAP_DISABLED_BY_TIMEOUT => {
            writeln!(out, "[{epoch_seconds:.3}] {ANNOTATION_TIMEOUT}")
        }
        event_type if KEY_EVENT_TYPES.contains(&event_type) => writeln!(
            out,
            "[{epoch_seconds:.3}] t={event_type} kc={} flags=0x{:X}",
            event.keycode, event.flags
        ),
        event_type => writeln!(
            out,
            "[{epoch_seconds:.3}] t={event_type} l({}, {}) flags=0x{:X}",
            event.location.0, event.location.1, event.flags
        ),
    }
}

/// A fixed-size stack line buffer so the tap callback allocates nothing.
struct LineBuffer {
    bytes: [u8; LINE_CAPACITY],
    len: usize,
}

impl LineBuffer {
    const fn new() -> Self {
        Self {
            bytes: [0_u8; LINE_CAPACITY],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        let bytes = self.bytes.get(..self.len).unwrap_or(self.bytes.as_slice());
        std::str::from_utf8(bytes).unwrap_or("")
    }
}

impl fmt::Write for LineBuffer {
    fn write_str(&mut self, fragment: &str) -> fmt::Result {
        let end = self.len.saturating_add(fragment.len());
        let Some(destination) = self.bytes.get_mut(self.len..end) else {
            return Err(fmt::Error);
        };
        destination.copy_from_slice(fragment.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn epoch_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

fn write_event_line(file: &File, event: &DebugTapEvent, epoch: f64) {
    let mut line = LineBuffer::new();
    if format_event_line(event, epoch, &mut line).is_err() {
        return;
    }
    let mut writer = file;
    let _ = writer.write_all(line.as_str().as_bytes());
}

fn event_sink(file: File) -> DebugTapSink {
    Arc::new(move |event: DebugTapEvent| {
        write_event_line(&file, &event, epoch_seconds());
    })
}

fn open_log_file(path: &Path) -> Option<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(LOG_FILE_MODE)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .ok()
}

fn create_tap_with(
    pid: i32,
    event_mask: u64,
    path: &Path,
    open: impl FnOnce(&Path) -> Option<File>,
    create: impl FnOnce(i32, u64, DebugTapSink) -> Option<Box<dyn Send>>,
) -> Option<Box<dyn Send>> {
    let file = open(path)?;
    let sink = event_sink(file);
    create(pid, event_mask, sink)
}

fn system_create_tap(pid: i32, event_mask: u64, path: &Path) -> Option<Box<dyn Send>> {
    create_tap_with(pid, event_mask, path, open_log_file, |pid, mask, sink| {
        ffi::create_debug_tap(pid, mask, sink).map(|tap| Box::new(tap) as Box<dyn Send>)
    })
}

type CreateTapFn = dyn Fn(i32, u64, &Path) -> Option<Box<dyn Send>> + Send + Sync;
type ScheduleFn = dyn Fn(Duration, Box<dyn FnOnce() + Send>) -> Option<Box<dyn Send>> + Send + Sync;

/// Hold the injected callbacks that back [`MacDebugTap`].
#[derive(Clone)]
pub(crate) struct DebugTapSeams {
    pub(crate) create_tap: Arc<CreateTapFn>,
    pub(crate) schedule: Arc<ScheduleFn>,
}

fn system_seams() -> DebugTapSeams {
    DebugTapSeams {
        create_tap: Arc::new(system_create_tap),
        schedule: Arc::new(system_schedule),
    }
}

fn schedule_with(
    duration: Duration,
    expire: Box<dyn FnOnce() + Send>,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
) -> Option<Box<dyn Send>> {
    let (sender, receiver) = channel::<()>();
    let worker = Box::new(move || wait_for_expiry(receiver, duration, expire));
    spawn(worker).ok()?;
    Some(Box::new(sender))
}

fn system_schedule(duration: Duration, expire: Box<dyn FnOnce() + Send>) -> Option<Box<dyn Send>> {
    schedule_with(duration, expire, |worker| {
        std::thread::Builder::new()
            .name("anton-cu-debug-tap-stop".to_owned())
            .spawn(worker)
            .map(|_handle| ())
    })
}

fn wait_for_expiry(receiver: Receiver<()>, duration: Duration, expire: impl FnOnce()) {
    if matches!(
        receiver.recv_timeout(duration),
        Err(RecvTimeoutError::Timeout)
    ) {
        expire();
    }
}

struct ActiveTap {
    id: u64,
    _tap: Box<dyn Send>,
    _timer: Option<Box<dyn Send>>,
}

type Registry = Arc<Mutex<HashMap<i32, ActiveTap>>>;

fn next_tap_id() -> u64 {
    static NEXT_TAP_ID: AtomicU64 = AtomicU64::new(1);
    NEXT_TAP_ID.fetch_add(1, Ordering::SeqCst)
}

fn lock_registry(
    registry: &Mutex<HashMap<i32, ActiveTap>>,
) -> MutexGuard<'_, HashMap<i32, ActiveTap>> {
    registry.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stop_in(registry: &Mutex<HashMap<i32, ActiveTap>>, pid: i32, id: u64) {
    let mut guard = lock_registry(registry);
    let matches = guard.get(&pid).is_some_and(|entry| entry.id == id);
    if matches {
        drop(guard.remove(&pid));
    }
}

/// The macOS host that implements the core `debug_tap` seam.
#[derive(Clone)]
pub struct MacDebugTap {
    seams: DebugTapSeams,
    registry: Registry,
}

impl fmt::Debug for MacDebugTap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacDebugTap")
            .finish_non_exhaustive()
    }
}

impl MacDebugTap {
    /// Build the host wired to the live macOS tap seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
            registry: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: DebugTapSeams) -> Self {
        Self {
            seams,
            registry: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[cfg(test)]
    fn active_pids(&self) -> Vec<i32> {
        let mut pids: Vec<i32> = lock_registry(&self.registry).keys().copied().collect();
        pids.sort_unstable();
        pids
    }
}

impl DebugTapHost for MacDebugTap {
    fn tap_for_pid(&self, pid: i32, mask: &[u8], seconds: f64) -> Result<(), DebugTapError> {
        let event_mask = cg_event_mask(mask);
        let path = log_path(pid);
        let Some(tap) = (self.seams.create_tap)(pid, event_mask, &path) else {
            return Err(DebugTapError::TapCreateFailed { pid });
        };
        let id = next_tap_id();
        {
            let mut registry = lock_registry(&self.registry);
            drop(registry.insert(
                pid,
                ActiveTap {
                    id,
                    _tap: tap,
                    _timer: None,
                },
            ));
        }
        let expire_registry = Arc::clone(&self.registry);
        let duration = Duration::try_from_secs_f64(seconds).unwrap_or(Duration::ZERO);
        let Some(timer) = (self.seams.schedule)(
            duration,
            Box::new(move || stop_in(&expire_registry, pid, id)),
        ) else {
            let mut registry = lock_registry(&self.registry);
            let matches = registry.get(&pid).is_some_and(|entry| entry.id == id);
            if matches {
                drop(registry.remove(&pid));
            }
            return Err(DebugTapError::TimerUnavailable { pid });
        };
        let mut registry = lock_registry(&self.registry);
        if let Some(entry) = registry.get_mut(&pid) {
            if entry.id == id {
                entry._timer = Some(timer);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
