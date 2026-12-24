// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for shareable-content query and cache semantics.

use std::cell::Cell;

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;

use super::{
    ShareableContent, ShareableContentCache, ShareableContentGeometry, ShareableDisplay,
    ShareableWindow, fetch_shareable_content,
};

fn fetch_ok() -> Result<ShareableContent, CaptureError> {
    Ok(ShareableContent::default())
}

fn fetch_err() -> Result<ShareableContent, CaptureError> {
    Err(CaptureError::Message("fetch failed".to_owned()))
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn sample_content(width: f64) -> ShareableContent {
    ShareableContent {
        windows: vec![ShareableWindow {
            window_id: 7,
            pid: 42,
            bundle_id: Some("com.example.app".to_owned()),
            frame: rect(0.0, 0.0, width, 80.0),
        }],
        displays: vec![ShareableDisplay {
            display_id: 1,
            frame: rect(0.0, 0.0, 1440.0, 900.0),
            backing_scale: 2.0,
        }],
    }
}

fn sample_geometry(width: f64) -> ShareableContentGeometry {
    ShareableContentGeometry::from_content(&sample_content(width))
}

fn sample_loader(calls: &Cell<usize>, width: f64) -> Result<ShareableContent, CaptureError> {
    calls.set(calls.get() + 1);
    Ok(sample_content(width))
}

#[test]
fn test_query_cache_reuses_refreshes_and_propagates_fetch_errors() {
    let mut cache = ShareableContentCache::new();
    let good: fn() -> Result<ShareableContent, CaptureError> = fetch_ok;
    let first = cache.current(false, good).expect("first fetch");
    assert!(first.windows.is_empty());
    let second = cache.current(false, good).expect("cached content");
    assert!(second.displays.is_empty());
    let refreshed = cache.current(true, good).expect("refreshed content");
    assert!(refreshed.windows.is_empty());

    let bad: fn() -> Result<ShareableContent, CaptureError> = fetch_err;
    assert!(matches!(
        cache.current(true, bad),
        Err(CaptureError::Message(message)) if message == "fetch failed"
    ));
    let mut empty = ShareableContentCache::new();
    assert!(empty.current(false, bad).is_err());
    assert!(empty.current(false, good).is_ok());
}

#[test]
fn test_query_fetch_shareable_content_forwards_the_query_flags() {
    let flags = std::cell::Cell::new(None);
    let content = fetch_shareable_content(|exclude_desktop, on_screen_only| {
        flags.set(Some((exclude_desktop, on_screen_only)));
        Ok(ShareableContent::default())
    })
    .expect("fetch succeeds");
    assert_eq!(flags.get(), Some((false, true)));
    assert!(content.windows.is_empty());
    let error = fetch_shareable_content(|_, _| fetch_err())
        .err()
        .map(|error| error.to_string());
    assert_eq!(error, Some("fetch failed".to_owned()));
}

#[test]
fn test_query_geometry_validated_cache_reuses_matching_geometry() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);

    // Act
    let first_width = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load")
        .windows[0]
        .frame
        .width;
    let second_width = cache
        .current_geometry(
            false,
            1.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 999.0),
        )
        .expect("cached content")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!((first_width, second_width), (100.0, 100.0));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_query_geometry_validated_cache_refreshes_on_geometry_mismatch() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);
    let first_width = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load")
        .windows[0]
        .frame
        .width;

    // Act
    let second_width = cache
        .current_geometry(
            false,
            1.0,
            || Some(sample_geometry(200.0)),
            || sample_loader(&calls, 200.0),
        )
        .expect("refreshed content")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!((first_width, second_width), (100.0, 200.0));
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_query_geometry_validated_cache_refreshes_on_missing_live_geometry() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);
    let _ = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load");

    // Act
    let width = cache
        .current_geometry(false, 1.0, || None, || sample_loader(&calls, 200.0))
        .expect("refreshed content")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!(width, 200.0);
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_query_geometry_validated_cache_does_not_reuse_unvalidated_entry() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);
    let _ = cache
        .current_geometry(false, 0.0, || None, || sample_loader(&calls, 100.0))
        .expect("first load");

    // Act
    let width = cache
        .current_geometry(
            false,
            1.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 200.0),
        )
        .expect("validated load")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!(width, 200.0);
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_query_geometry_validated_cache_evicts_after_ttl() {
    // Arrange
    let mut cache = ShareableContentCache::new().with_ttl(5.0);
    let calls = Cell::new(0);
    let _ = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load");

    // Act
    let cached_width = cache
        .current_geometry(
            false,
            4.9,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 999.0),
        )
        .expect("cached content")
        .windows[0]
        .frame
        .width;
    let expired_width = cache
        .current_geometry(
            false,
            5.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 200.0),
        )
        .expect("expired reload")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!((cached_width, expired_width), (100.0, 200.0));
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_query_geometry_validated_cache_refresh_and_invalidate_force_reload() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);
    let _ = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load");

    // Act
    let refreshed_width = cache
        .current_geometry(
            true,
            1.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 200.0),
        )
        .expect("refreshed content")
        .windows[0]
        .frame
        .width;
    cache.invalidate();
    let invalidated_width = cache
        .current_geometry(
            false,
            2.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 300.0),
        )
        .expect("reloaded content")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!((refreshed_width, invalidated_width), (200.0, 300.0));
    assert_eq!(calls.get(), 3);
}

#[test]
fn test_query_geometry_validated_cache_propagates_load_error_and_keeps_previous() {
    // Arrange
    let mut cache = ShareableContentCache::new();
    let calls = Cell::new(0);
    let _ = cache
        .current_geometry(
            false,
            0.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 100.0),
        )
        .expect("first load");

    // Act
    let failed = cache
        .current_geometry(
            false,
            1.0,
            || Some(sample_geometry(200.0)),
            || -> Result<ShareableContent, CaptureError> {
                calls.set(calls.get() + 1);
                fetch_err()
            },
        )
        .err();
    let kept_width = cache
        .current_geometry(
            false,
            2.0,
            || Some(sample_geometry(100.0)),
            || sample_loader(&calls, 999.0),
        )
        .expect("previous entry kept")
        .windows[0]
        .frame
        .width;

    // Assert
    assert_eq!(
        failed,
        Some(CaptureError::Message("fetch failed".to_owned()))
    );
    assert_eq!(kept_width, 100.0);
    assert_eq!(calls.get(), 2);
}

#[test]
fn test_query_shareable_content_geometry_sorts_windows_and_displays() {
    // Arrange
    let content = ShareableContent {
        windows: vec![
            ShareableWindow {
                window_id: 9,
                pid: 1,
                bundle_id: None,
                frame: rect(10.0, 10.0, 5.0, 5.0),
            },
            ShareableWindow {
                window_id: 3,
                pid: 2,
                bundle_id: None,
                frame: rect(0.0, 0.0, 2.0, 2.0),
            },
        ],
        displays: vec![
            ShareableDisplay {
                display_id: 2,
                frame: rect(1440.0, 0.0, 1920.0, 1080.0),
                backing_scale: 1.0,
            },
            ShareableDisplay {
                display_id: 1,
                frame: rect(0.0, 0.0, 1440.0, 900.0),
                backing_scale: 2.0,
            },
        ],
    };

    // Act
    let geometry = ShareableContentGeometry::from_content(&content);
    let ids: (Vec<u32>, Vec<u32>) = (
        geometry
            .windows
            .iter()
            .map(|window| window.window_id)
            .collect(),
        geometry
            .displays
            .iter()
            .map(|display| display.display_id)
            .collect(),
    );

    // Assert
    assert_eq!(ids, (vec![3, 9], vec![1, 2]));
    assert_eq!(geometry.windows[0].frame, rect(0.0, 0.0, 2.0, 2.0));
    assert_eq!(
        geometry.displays[1].frame,
        rect(1440.0, 0.0, 1920.0, 1080.0)
    );
}
