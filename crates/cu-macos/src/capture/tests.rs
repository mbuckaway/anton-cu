// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the capture preflight seam.

use std::cell::Cell;
use std::sync::Mutex;

use cu_core::screenshot::{CaptureError, CaptureResult, ScreenshotRequest};

use super::{
    lease_key, lease_pool, monotonic_seconds, preflight, preflight_with, with_capture_lease,
};
use crate::capture::pool::CaptureLeasePool;

fn granted() -> bool {
    true
}

fn denied() -> bool {
    false
}

#[test]
fn test_capture_preflight_with_probe_returns_ok_or_permission_denied() {
    let probe: fn() -> bool = granted;
    assert_eq!(preflight_with(probe), Ok(()));
    let probe: fn() -> bool = denied;
    assert_eq!(preflight_with(probe), Err(CaptureError::PermissionDenied));
    let probe: fn() -> bool = denied;
    assert_eq!(
        preflight_with(probe).expect_err("denied probe").to_string(),
        "screen recording permission denied"
    );
}

fn capture_ok() -> Result<CaptureResult, CaptureError> {
    Ok(CaptureResult {
        image_data: vec![1],
        pixel_width: 1,
        pixel_height: 1,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    })
}

fn request(maintain_window_capture: bool, window_id: Option<u32>) -> ScreenshotRequest {
    ScreenshotRequest {
        maintain_window_capture,
        window_id,
        ..ScreenshotRequest::default()
    }
}

#[test]
fn test_capture_lease_key_and_monotonic_clock() {
    assert_eq!(
        lease_key(&request(true, Some(7))).as_deref(),
        Some("window:7")
    );
    assert_eq!(lease_key(&request(false, Some(7))), None);
    assert_eq!(lease_key(&request(true, None)), None);
    let first = monotonic_seconds();
    let second = monotonic_seconds();
    assert!(first.is_finite());
    assert!(first >= 0.0);
    assert!(second >= first);
    assert!(lease_pool().lock().is_ok());
}

#[test]
fn test_capture_lease_is_acquired_and_retained_only_under_pool_condition() {
    let pool = Mutex::new(CaptureLeasePool::default());
    let observed_empty = Cell::new(false);
    let result = with_capture_lease(&request(false, Some(7)), &pool, 100.0, || {
        observed_empty.set(pool.lock().expect("pool").entries().is_empty());
        capture_ok()
    })
    .expect("non-leased capture");
    assert_eq!((result.pixel_width, result.pixel_height), (1, 1));
    assert!(observed_empty.get());
    assert!(pool.lock().expect("pool").entries().is_empty());

    let observed_lease = Cell::new(None);
    let _result = with_capture_lease(&request(true, Some(7)), &pool, 100.0, || {
        observed_lease.set(pool.lock().expect("pool").deadline("window:7"));
        capture_ok()
    })
    .expect("leased capture");
    assert_eq!(observed_lease.get(), Some(130.0));
    assert_eq!(pool.lock().expect("pool").deadline("window:7"), Some(130.0));

    let _result = with_capture_lease(&request(true, Some(7)), &pool, 105.0, capture_ok)
        .expect("reused lease");
    assert_eq!(pool.lock().expect("pool").deadline("window:7"), Some(135.0));

    assert_eq!(
        with_capture_lease(&request(true, Some(7)), &pool, 106.0, || {
            Err(CaptureError::Message("failed".to_owned()))
        }),
        Err(CaptureError::Message("failed".to_owned()))
    );
    assert_eq!(pool.lock().expect("pool").deadline("window:7"), None);
}

#[test]
fn test_capture_lease_skips_pool_for_unpooled_ok_capture() {
    let pool = Mutex::new(CaptureLeasePool::default());
    let result = with_capture_lease(&request(false, Some(7)), &pool, 120.0, capture_ok)
        .expect("unpooled capture");
    assert_eq!((result.pixel_width, result.pixel_height), (1, 1));
    assert!(pool.lock().expect("pool").entries().is_empty());
}

#[test]
fn test_capture_preflight_matches_screen_recording_permission() {
    let expected = crate::ffi::screen_recording_granted()
        .then_some(())
        .ok_or(CaptureError::PermissionDenied);
    assert_eq!(preflight(), expected);
}

const CAPTURE_CALL_PATTERNS: [&str; 9] = [
    "thread::sleep",
    "std::thread::sleep",
    "sleep(",
    "usleep(",
    "nanosleep(",
    ".timeout(",
    "timeout(",
    ".retry(",
    "retry(",
];

struct SourceScan {
    files: Vec<String>,
    offending_lines: Vec<String>,
}

fn capture_source_files(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = Vec::new();
    let entries =
        std::fs::read_dir(dir).map_err(|error| format!("read {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("entry in {}: {error}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            files.extend(capture_source_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && path.file_name().is_none_or(|name| name != "tests.rs")
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn is_capture_call(line: &str) -> bool {
    CAPTURE_CALL_PATTERNS
        .iter()
        .any(|pattern| line.contains(pattern))
}

fn scan_capture_sources() -> Result<SourceScan, String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/capture");
    let paths = capture_source_files(&root)?;
    let mut files = Vec::with_capacity(paths.len());
    let mut offending_lines = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        files.push(path.display().to_string());
        for (number, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            if is_capture_call(line) {
                offending_lines.push(format!("{}:{}: {line}", path.display(), number + 1));
            }
        }
    }
    Ok(SourceScan {
        files,
        offending_lines,
    })
}

#[test]
fn capture_source_has_no_sleep_retry_or_timeout_calls() {
    // The capture path must not sleep, retry or time out: a doc-comment mention
    // of "retry" is allowed, but a call in code is a defect.
    let scan = scan_capture_sources().expect("scan capture sources");

    assert!(scan.files.len() >= 9, "scanned capture source files");
    assert_eq!(scan.offending_lines, Vec::<String>::new());
}
