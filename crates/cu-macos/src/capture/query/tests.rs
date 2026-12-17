// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for shareable-content query and cache semantics.

use cu_core::screenshot::CaptureError;

use super::{ShareableContent, ShareableContentCache, fetch_shareable_content};

fn fetch_ok() -> Result<ShareableContent, CaptureError> {
    Ok(ShareableContent::default())
}

fn fetch_err() -> Result<ShareableContent, CaptureError> {
    Err(CaptureError::Message("fetch failed".to_owned()))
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
