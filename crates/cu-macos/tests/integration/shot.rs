// SPDX-License-Identifier: LicenseRef-Proprietary

//! Integration RE3 parity selectors: shot01, shot06, shot13.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureResult};
use cu_macos::capture::mask::{AUTH_MASK_BUNDLES, MaskedImage, post_process};
use cu_macos::capture::pool::{
    CaptureLeasePool, MAINTENANCE_TICK_MS, POOL_IDLE_SECONDS, POOL_MAX_ENTRIES, should_use_pool,
};
use cu_macos::capture::preflight_with;
use cu_macos::capture::query::ShareableWindow;
use serde_json::Value;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/screenshots/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn shot01_permission_preflight() {
    let denied = preflight_with(|| false);
    assert_eq!(denied, Err(CaptureError::PermissionDenied));
    assert_eq!(preflight_with(|| true), Ok(()));
    assert!(!denied.expect_err("permission error").to_string().is_empty());
}

#[test]
fn shot06_auth_dialog_masking() {
    assert_eq!(
        AUTH_MASK_BUNDLES,
        [
            "com.apple.SecurityAgent",
            "com.apple.LocalAuthentication.UIAgent"
        ]
    );
    let display = rect(0.0, 0.0, 80.0, 60.0);
    let windows = vec![
        ShareableWindow {
            window_id: 1,
            pid: 10,
            bundle_id: Some("com.apple.SecurityAgent".to_owned()),
            frame: rect(10.0, 10.0, 10.0, 10.0),
        },
        ShareableWindow {
            window_id: 2,
            pid: 11,
            bundle_id: Some("com.apple.LocalAuthentication.UIAgent".to_owned()),
            frame: rect(30.0, 10.0, 10.0, 10.0),
        },
        ShareableWindow {
            window_id: 3,
            pid: 12,
            bundle_id: Some("com.example.App".to_owned()),
            frame: rect(50.0, 30.0, 10.0, 10.0),
        },
    ];
    let mut image = MaskedImage::new(80, 60);
    image.pixels.fill(200);
    let encode_masks = std::cell::RefCell::new(Vec::new());
    let result = post_process(&mut image, &windows, display, None, |masked| {
        encode_masks.borrow_mut().extend(masked.masks.clone());
        Ok(CaptureResult {
            image_data: vec![1, 2, 3],
            pixel_width: 80,
            pixel_height: 60,
            sampled_rect_in_window: None,
            is_blank: false,
            frame_readiness_failure: None,
        })
    })
    .expect("post process");
    assert_eq!(result.image_data, vec![1, 2, 3]);
    let masks = encode_masks.borrow();
    assert_eq!(masks.len(), 2, "both auth agents masked before encode");
    assert!(!masks.contains(&rect(50.0, 30.0, 10.0, 10.0)));
    assert_eq!(image.masks.len(), 2);
    // Pixel (10, 10) is inside the first auth mask and was blanked.
    assert_eq!(image.pixels[(10 * 80 + 10) * 4], 0);
    // Pixel (50, 30) is the non-auth window and remains untouched.
    assert_eq!(image.pixels[(30 * 80 + 50) * 4], 200);

    let mut cropped = MaskedImage::new(80, 60);
    let missing = post_process(
        &mut cropped,
        &windows,
        display,
        Some(rect(90.0, 10.0, 20.0, 20.0)),
        |_| {
            Ok(CaptureResult {
                image_data: Vec::new(),
                pixel_width: 0,
                pixel_height: 0,
                sampled_rect_in_window: None,
                is_blank: false,
                frame_readiness_failure: None,
            })
        },
    );
    assert_eq!(
        missing,
        Err(CaptureError::Crop(
            "requested window crop is outside the captured display".to_owned()
        ))
    );
}

#[test]
fn shot13_lease_pool() -> Result<(), Box<dyn std::error::Error>> {
    let data = fixture("lease-pool.json")?;
    let pool = &data["observed"]["pool_singleton"]["init_parameters"];
    assert_eq!(pool["idle_seconds"], 30.0);
    assert_eq!(pool["automatic_maintenance"], true);
    assert_eq!(pool["maximum_entries"], 4);
    assert_eq!(POOL_IDLE_SECONDS, 30.0);
    assert_eq!(POOL_MAX_ENTRIES, 4);
    assert!(
        data["observed"]["reuse_and_expiry"]["maintenance_loop"]
            .as_str()
            .is_some_and(|text| text.contains("sleeps 1_000_000_000 ns (1 s) per tick"))
    );
    assert_eq!(MAINTENANCE_TICK_MS, 1_000);
    assert!(should_use_pool(true, Some(7)));
    assert!(!should_use_pool(false, Some(7)));
    assert!(!should_use_pool(true, None));

    let mut pool = CaptureLeasePool::default();
    assert!(pool.acquire("k1", 100.0));
    assert_eq!(pool.deadline("k1"), Some(130.0));
    assert!(!pool.acquire("k1", 105.0), "reuse refreshes the deadline");
    assert_eq!(pool.deadline("k1"), Some(135.0));
    pool.release("k1", true, 110.0);
    assert_eq!(pool.deadline("k1"), Some(140.0));
    pool.sweep(139.9);
    assert_eq!(pool.entries().len(), 1);
    pool.sweep(140.0);
    assert!(pool.entries().is_empty());
    pool.release("k1", false, 150.0);
    let _ = &mut pool;
    for key in ["a", "b", "c", "d"] {
        pool.acquire(key, 200.0);
    }
    assert_eq!(pool.entries().len(), 4);
    pool.acquire("e", 210.0);
    assert_eq!(
        pool.entries().len(),
        4,
        "capacity evicts the earliest deadline"
    );
    assert!(pool.entries().iter().all(|entry| entry.key != "a"));
    pool.close_prefix("b");
    assert!(pool.entries().iter().all(|entry| entry.key != "b"));
    Ok(())
}
