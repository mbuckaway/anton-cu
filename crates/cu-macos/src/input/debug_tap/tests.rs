// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `debug_tap` host seams (RE10 RT97).

use std::collections::VecDeque;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cu_core::input::debug_tap::{DebugTapError, DebugTapHost};
use cu_core::tools::debug_tap::debug_tap_mask;

use super::{
    DebugTapSeams, MacDebugTap, cg_event_mask, create_tap_with, event_sink, format_event_line,
    log_path, open_log_file, schedule_with, system_create_tap, system_schedule, wait_for_expiry,
    write_event_line,
};
use crate::ffi::DebugTapEvent;

type ExpireSlot = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;
type ExpireQueue = Arc<Mutex<VecDeque<Box<dyn FnOnce() + Send>>>>;

struct DropCounter {
    drops: Arc<AtomicUsize>,
}

impl Drop for DropCounter {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

fn drop_counter(drops: &Arc<AtomicUsize>) -> Box<dyn Send> {
    Box::new(DropCounter {
        drops: Arc::clone(drops),
    })
}

fn tap_event(event_type: u32, keycode: i64, flags: u64, location: (f64, f64)) -> DebugTapEvent {
    DebugTapEvent {
        event_type,
        keycode,
        flags,
        location,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn test_debug_tap_cg_event_mask_mouse_only_matches_the_mouse_event_mask() {
    // Arrange / Act
    let mask = cg_event_mask(debug_tap_mask(true));

    // Assert
    assert_eq!(mask, (1_u64 << 1) | (1_u64 << 2));
}

#[test]
fn test_debug_tap_cg_event_mask_full_matches_the_full_event_mask() {
    // Arrange / Act
    let mask = cg_event_mask(debug_tap_mask(false));

    // Assert
    assert_eq!(
        mask,
        (1_u64 << 1)
            | (1_u64 << 2)
            | (1_u64 << 3)
            | (1_u64 << 4)
            | (1_u64 << 5)
            | (1_u64 << 6)
            | (1_u64 << 7)
            | (1_u64 << 22)
            | (1_u64 << 10)
            | (1_u64 << 11)
            | (1_u64 << 12)
    );
}

#[test]
fn test_debug_tap_cg_event_mask_skips_event_type_0x40() {
    // Act
    let skip_only = cg_event_mask(&[0x40]);
    let mixed = cg_event_mask(&[0x40, 3]);

    // Assert
    assert_eq!(skip_only, 0);
    assert_eq!(mixed, 1_u64 << 3);
}

#[test]
fn test_debug_tap_cg_event_mask_skips_event_types_above_0x40() {
    // Act
    let mask = cg_event_mask(&[0x41, 0x80]);

    // Assert
    assert_eq!(mask, 0);
}

#[test]
fn test_debug_tap_log_path_returns_the_pid_tmp_log_path() {
    // Act
    let path = log_path(42);

    // Assert
    assert_eq!(path, PathBuf::from("/tmp/kimicu-pidtap-42.log"));
}

#[test]
fn test_debug_tap_format_event_line_key_event_writes_type_keycode_and_flags() {
    // Arrange
    let event = tap_event(10, 36, 0x0010_0000, (0.0, 0.0));
    let mut line = String::new();

    // Act
    let result = format_event_line(&event, 1_700_000_000.5, &mut line);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(line, "[1700000000.500] t=10 kc=36 flags=0x100000\n");
}

#[test]
fn test_debug_tap_format_event_line_mouse_event_writes_type_location_and_flags() {
    // Arrange
    let event = tap_event(1, 0, 0x10, (12.5, -3.25));
    let mut line = String::new();

    // Act
    let result = format_event_line(&event, 1.0, &mut line);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(line, "[1.000] t=1 l(12.5, -3.25) flags=0x10\n");
}

#[test]
fn test_debug_tap_format_event_line_user_input_disable_writes_the_annotation() {
    // Arrange
    let event = tap_event(0xFFFF_FFFF, 0, 0, (0.0, 0.0));
    let mut line = String::new();

    // Act
    let result = format_event_line(&event, 2.0, &mut line);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(line, "[2.000] event_tap_disabled_by_user_input\n");
}

#[test]
fn test_debug_tap_format_event_line_timeout_disable_writes_the_annotation() {
    // Arrange
    let event = tap_event(0xFFFF_FFFE, 0, 0, (0.0, 0.0));
    let mut line = String::new();

    // Act
    let result = format_event_line(&event, 3.0, &mut line);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(line, "[3.000] event_tap_disabled_by_timeout\n");
}

#[test]
fn test_debug_tap_write_event_line_appends_one_line_per_event()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");
    let file = std::fs::File::create(&path)?;
    let key = tap_event(10, 36, 0, (0.0, 0.0));
    let mouse = tap_event(1, 0, 0x10000, (4.0, 5.0));

    // Act
    write_event_line(&file, &key, 2.0);
    write_event_line(&file, &mouse, 3.0);
    let text = std::fs::read_to_string(&path)?;

    // Assert
    assert_eq!(
        text,
        "[2.000] t=10 kc=36 flags=0x0\n[3.000] t=1 l(4, 5) flags=0x10000\n"
    );
    Ok(())
}

#[test]
fn test_debug_tap_write_event_line_skips_a_line_that_does_not_fit()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");
    let file = std::fs::File::create(&path)?;
    let event = tap_event(1, 0, 0, (f64::MAX, f64::MAX));

    // Act
    write_event_line(&file, &event, 1.0);
    let text = std::fs::read_to_string(&path)?;

    // Assert
    assert_eq!(text, "");
    Ok(())
}

#[test]
fn test_debug_tap_open_log_file_creates_the_log_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");

    // Act
    let file = open_log_file(&path);

    // Assert
    assert_eq!(
        file.and_then(|file| file.metadata().ok())
            .map(|metadata| metadata.len()),
        Some(0)
    );
    assert!(path.exists());
    Ok(())
}

#[test]
fn test_debug_tap_open_log_file_creates_with_0600_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");

    // Act
    let _file = open_log_file(&path).ok_or("log file")?;
    let mode = std::fs::metadata(&path)?.permissions().mode() & 0o777;

    // Assert
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn test_debug_tap_open_log_file_refuses_a_symlink() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let target = dir.path().join("target.log");
    std::fs::write(&target, "keep")?;
    let link = dir.path().join("tap.log");
    std::os::unix::fs::symlink(&target, &link)?;

    // Act
    let file = open_log_file(&link);

    // Assert
    assert_eq!(file.map(|_| ()), None);
    assert_eq!(std::fs::read_to_string(&target)?, "keep");
    Ok(())
}

#[test]
fn test_debug_tap_open_log_file_returns_none_for_a_missing_parent() {
    // Arrange
    let path = Path::new("/nonexistent-anton-cu-dir/tap.log");

    // Act
    let file = open_log_file(path);

    // Assert
    assert_eq!(file.map(|_| ()), None);
}

#[test]
fn test_debug_tap_event_sink_writes_a_formatted_line() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");
    let file = std::fs::File::create(&path)?;
    let sink = event_sink(file);
    let event = tap_event(10, 36, 0, (0.0, 0.0));

    // Act
    sink(event);
    let text = std::fs::read_to_string(&path)?;

    // Assert
    assert!(
        text.starts_with('['),
        "the line starts with the epoch bracket: {text}"
    );
    assert!(
        text.ends_with("] t=10 kc=36 flags=0x0\n"),
        "the line carries the event fields: {text}"
    );
    Ok(())
}

#[test]
fn test_debug_tap_create_tap_with_wires_open_and_create() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");
    let seen = Arc::new(Mutex::new(None));
    let capture = Arc::clone(&seen);
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);

    // Act
    let result = create_tap_with(
        42,
        6,
        &path,
        |path| std::fs::File::create(path).ok(),
        move |pid, mask, _sink| {
            *lock(&capture) = Some((pid, mask));
            Some(drop_counter(&guard_drops))
        },
    );

    // Assert
    assert_eq!(result.map(|_| ()), Some(()));
    assert_eq!(*lock(&seen), Some((42, 6)));
    assert!(path.exists());
    Ok(())
}

#[test]
fn test_debug_tap_create_tap_with_skips_create_when_the_log_cannot_open() {
    // Arrange
    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);
    let path = Path::new("/nonexistent-anton-cu-dir/tap.log");

    // Act
    let result = create_tap_with(
        42,
        6,
        path,
        |_path| None,
        move |_pid, _mask, _sink| {
            flag.store(true, Ordering::SeqCst);
            Some(Box::new(()) as Box<dyn Send>)
        },
    );

    // Assert
    assert_eq!(result.map(|_| ()), None);
    assert!(!called.load(Ordering::SeqCst));
}

#[test]
fn test_debug_tap_create_tap_with_open_log_file_injects_create_result()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("tap.log");
    let seen = Arc::new(Mutex::new(None));
    let capture = Arc::clone(&seen);
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);

    // Act
    let tap = create_tap_with(
        42,
        cg_event_mask(debug_tap_mask(true)),
        &path,
        open_log_file,
        move |pid, mask, _sink| {
            *lock(&capture) = Some((pid, mask));
            Some(drop_counter(&guard_drops))
        },
    );

    // Assert
    assert_eq!(tap.map(|_| ()), Some(()));
    assert_eq!(
        lock(&seen).take(),
        Some((42, cg_event_mask(debug_tap_mask(true))))
    );
    assert_eq!(
        std::fs::metadata(&path)?.permissions().mode() & 0o777,
        0o600
    );
    Ok(())
}

#[test]
fn test_debug_tap_system_create_tap_returns_none_when_the_log_cannot_open() {
    // Arrange
    let path = Path::new("/nonexistent-anton-cu-dir/tap.log");

    // Act
    let result = system_create_tap(42, 0, path);

    // Assert
    assert_eq!(result.map(|_| ()), None);
}

#[test]
fn test_debug_tap_wait_for_expiry_runs_expire_after_the_timeout() {
    // Arrange
    let (_sender, receiver) = channel::<()>();
    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);

    // Act
    wait_for_expiry(receiver, Duration::ZERO, move || {
        flag.store(true, Ordering::SeqCst);
    });

    // Assert
    assert!(called.load(Ordering::SeqCst));
}

#[test]
fn test_debug_tap_wait_for_expiry_skips_expire_when_cancelled() {
    // Arrange
    let (sender, receiver) = channel::<()>();
    drop(sender);
    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);

    // Act
    wait_for_expiry(receiver, Duration::from_secs(60), move || {
        flag.store(true, Ordering::SeqCst);
    });

    // Assert
    assert!(!called.load(Ordering::SeqCst));
}

#[test]
fn test_debug_tap_system_schedule_cancels_when_the_guard_drops() {
    // Arrange
    let expired = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&expired);

    // Act
    let guard = system_schedule(
        Duration::from_secs(3600),
        Box::new(move || {
            flag.store(true, Ordering::SeqCst);
        }),
    );
    drop(guard);

    // Assert
    assert!(!expired.load(Ordering::SeqCst));
}

#[test]
fn test_debug_tap_mac_host_tap_create_failure_returns_the_exact_message() {
    // Arrange
    let seams = DebugTapSeams {
        create_tap: Arc::new(|_pid, _mask, _path| None),
        schedule: Arc::new(|_duration, _expire| Some(Box::new(()) as Box<dyn Send>)),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(false), 30.0);

    // Assert
    assert_eq!(result, Err(DebugTapError::TapCreateFailed { pid: 42 }));
    assert_eq!(
        DebugTapError::TapCreateFailed { pid: 42 }.to_string(),
        "tapCreateForPid failed for pid 42"
    );
}

#[test]
fn test_debug_tap_mac_host_tap_for_pid_passes_pid_mask_path_and_duration() {
    // Arrange
    let captured = Arc::new(Mutex::new(None));
    let create_capture = Arc::clone(&captured);
    let duration = Arc::new(Mutex::new(None));
    let schedule_capture = Arc::clone(&duration);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |pid, mask, path| {
            *lock(&create_capture) = Some((pid, mask, path.to_path_buf()));
            Some(Box::new(()) as Box<dyn Send>)
        }),
        schedule: Arc::new(move |seconds, _expire| {
            *lock(&schedule_capture) = Some(seconds);
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(true), 1.5);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        lock(&captured).take(),
        Some((42, cg_event_mask(debug_tap_mask(true)), log_path(42)))
    );
    assert_eq!(lock(&duration).take(), Some(Duration::from_millis(1500)));
}

#[test]
fn test_debug_tap_mac_host_expiry_stops_and_drops_the_tap() {
    // Arrange
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);
    let expire_slot: ExpireSlot = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&expire_slot);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |_pid, _mask, _path| Some(drop_counter(&guard_drops))),
        schedule: Arc::new(move |_duration, expire| {
            *lock(&slot) = Some(expire);
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);
    assert_eq!(host.tap_for_pid(42, debug_tap_mask(false), 30.0), Ok(()));

    // Act
    let expire = lock(&expire_slot).take().expect("expiry closure");
    expire();

    // Assert
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(host.active_pids(), Vec::<i32>::new());
}

#[test]
fn test_debug_tap_mac_host_replaces_an_active_tap_for_the_same_pid() {
    // Arrange
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |_pid, _mask, _path| Some(drop_counter(&guard_drops))),
        schedule: Arc::new(|_duration, _expire| Some(Box::new(()) as Box<dyn Send>)),
    };
    let host = MacDebugTap::with_seams(seams);
    assert_eq!(host.tap_for_pid(42, debug_tap_mask(false), 30.0), Ok(()));

    // Act
    let second = host.tap_for_pid(42, debug_tap_mask(false), 30.0);

    // Assert
    assert_eq!(second, Ok(()));
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(host.active_pids(), vec![42]);
}

#[test]
fn test_debug_tap_mac_host_negative_seconds_schedules_zero_duration() {
    // Arrange
    let duration = Arc::new(Mutex::new(None));
    let schedule_capture = Arc::clone(&duration);
    let seams = DebugTapSeams {
        create_tap: Arc::new(|_pid, _mask, _path| Some(Box::new(()) as Box<dyn Send>)),
        schedule: Arc::new(move |seconds, _expire| {
            *lock(&schedule_capture) = Some(seconds);
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(false), -1.0);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(lock(&duration).take(), Some(Duration::ZERO));
}

#[test]
fn test_debug_tap_mac_host_non_finite_seconds_schedules_zero_duration() {
    // Arrange
    let duration = Arc::new(Mutex::new(None));
    let schedule_capture = Arc::clone(&duration);
    let seams = DebugTapSeams {
        create_tap: Arc::new(|_pid, _mask, _path| Some(Box::new(()) as Box<dyn Send>)),
        schedule: Arc::new(move |seconds, _expire| {
            *lock(&schedule_capture) = Some(seconds);
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(false), f64::NAN);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(lock(&duration).take(), Some(Duration::ZERO));
}

#[test]
fn test_debug_tap_mac_host_immediate_expiry_leaves_no_active_tap() {
    // Arrange
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |_pid, _mask, _path| Some(drop_counter(&guard_drops))),
        schedule: Arc::new(|_duration, expire| {
            expire();
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(false), 0.0);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(host.active_pids(), Vec::<i32>::new());
}

#[test]
fn test_debug_tap_schedule_with_spawn_failure_returns_none() {
    // Arrange
    let expired = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&expired);

    // Act
    let result = schedule_with(
        Duration::from_secs(1),
        Box::new(move || {
            flag.store(true, Ordering::SeqCst);
        }),
        |_worker| Err(std::io::Error::other("spawn failed")),
    );

    // Assert
    assert_eq!(result.map(|_| ()), None);
    assert!(!expired.load(Ordering::SeqCst));
}

#[test]
fn test_debug_tap_mac_host_timer_failure_removes_the_tap_and_returns_error() {
    // Arrange
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |_pid, _mask, _path| Some(drop_counter(&guard_drops))),
        schedule: Arc::new(|_duration, _expire| None),
    };
    let host = MacDebugTap::with_seams(seams);

    // Act
    let result = host.tap_for_pid(42, debug_tap_mask(false), 30.0);

    // Assert
    assert_eq!(result, Err(DebugTapError::TimerUnavailable { pid: 42 }));
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(host.active_pids(), Vec::<i32>::new());
}

#[test]
fn test_debug_tap_mac_host_stale_timer_leaves_the_replacement_tap_active() {
    // Arrange
    let drops = Arc::new(AtomicUsize::new(0));
    let guard_drops = Arc::clone(&drops);
    let slots: ExpireQueue = Arc::new(Mutex::new(VecDeque::new()));
    let slots_schedule = Arc::clone(&slots);
    let seams = DebugTapSeams {
        create_tap: Arc::new(move |_pid, _mask, _path| Some(drop_counter(&guard_drops))),
        schedule: Arc::new(move |_duration, expire| {
            lock(&slots_schedule).push_back(expire);
            Some(Box::new(()) as Box<dyn Send>)
        }),
    };
    let host = MacDebugTap::with_seams(seams);
    assert_eq!(host.tap_for_pid(42, debug_tap_mask(false), 30.0), Ok(()));
    let stale = lock(&slots).pop_front().expect("first expiry");
    assert_eq!(host.tap_for_pid(42, debug_tap_mask(false), 30.0), Ok(()));

    // Act
    stale();

    // Assert
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(host.active_pids(), vec![42]);
    let fresh = lock(&slots).pop_front().expect("second expiry");
    fresh();
    assert_eq!(drops.load(Ordering::SeqCst), 2);
    assert_eq!(host.active_pids(), Vec::<i32>::new());
}
