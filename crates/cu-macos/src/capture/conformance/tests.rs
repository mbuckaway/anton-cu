// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the masked-auth-dialog conformance checks.

use cu_core::observation::snapshot::Bounds;
use cu_core::platform::WindowBounds;

use super::{
    AuthDialogEvidence, OnScreenWindow, auth_dialog_masked, auth_dialog_windows,
    max_channel_variance,
};

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn window(window_id: u32, pid: i32, layer: i32, frame: Bounds) -> OnScreenWindow {
    OnScreenWindow {
        window_id,
        pid,
        layer,
        frame,
    }
}

#[test]
fn test_conformance_auth_dialog_masked_requires_every_criterion() {
    let passed = AuthDialogEvidence {
        control_captured: true,
        control_non_blank: true,
        dialog_captured: true,
        dialog_is_blank: true,
        masked_region_variance: Some(0.0),
    };
    assert!(auth_dialog_masked(&passed));

    for failing in [
        AuthDialogEvidence {
            control_captured: false,
            ..passed
        },
        AuthDialogEvidence {
            control_non_blank: false,
            ..passed
        },
        AuthDialogEvidence {
            dialog_captured: false,
            ..passed
        },
        AuthDialogEvidence {
            dialog_is_blank: false,
            ..passed
        },
        AuthDialogEvidence {
            masked_region_variance: None,
            ..passed
        },
        AuthDialogEvidence {
            masked_region_variance: Some(0.01),
            ..passed
        },
    ] {
        assert!(!auth_dialog_masked(&failing));
    }
}

#[test]
fn test_conformance_max_channel_variance_is_zero_only_for_constant_pixels() {
    assert_eq!(max_channel_variance(&[]), None);
    assert_eq!(max_channel_variance(&[0, 0, 0]), None);
    assert_eq!(max_channel_variance(&[0, 0, 0, 0]), Some(0.0));

    let blank = vec![0_u8; 8 * 6 * 4];
    assert_eq!(max_channel_variance(&blank), Some(0.0));

    let constant_white = vec![255_u8; 4 * 4 * 4];
    assert_eq!(max_channel_variance(&constant_white), Some(0.0));

    let mut one_channel_varies = vec![0_u8; 4 * 4 * 4];
    one_channel_varies[3] = 1;
    let variance = max_channel_variance(&one_channel_varies).expect("variance");
    assert!(variance > 0.0);
    // One alpha byte of 1 among 16 pixels: population variance = 1/16 - 1/256.
    assert!((variance - (1.0 / 16.0 - 1.0 / 256.0)).abs() < 1e-12);
}

#[test]
fn test_conformance_auth_dialog_windows_filters_bundles_and_sorts_by_area() {
    let windows = [
        window(10, 100, 0, rect(0.0, 0.0, 10.0, 10.0)),
        window(20, 200, 1000, rect(0.0, 0.0, 30.0, 20.0)),
        window(30, 201, 0, rect(5.0, 5.0, 60.0, 40.0)),
        window(40, 300, 0, rect(0.0, 0.0, 100.0, 100.0)),
        window(50, 400, 0, rect(0.0, 0.0, 0.0, 10.0)),
        window(60, 999, 0, rect(0.0, 0.0, 5.0, 5.0)),
    ];
    let bundle_for_pid = |pid: i32| match pid {
        100 => Some("com.apple.SecurityAgent".to_owned()),
        200 => Some("com.apple.LocalAuthentication.UIAgent".to_owned()),
        201 => Some("com.apple.SecurityAgent".to_owned()),
        300 => Some("com.example.App".to_owned()),
        400 => Some("com.apple.SecurityAgent".to_owned()),
        999 => None,
        _ => Some("com.apple.SecurityAgent".to_owned()),
    };
    let found = auth_dialog_windows(&windows, bundle_for_pid);
    let ids: Vec<u32> = found.iter().map(|window| window.window_id).collect();
    assert_eq!(ids, vec![30, 20, 10]);
    assert_eq!(found[0].bundle_id, "com.apple.SecurityAgent");
    assert_eq!(found[0].layer, 0);
    assert_eq!(found[1].bundle_id, "com.apple.LocalAuthentication.UIAgent");
    assert_eq!(found[1].layer, 1000);
}

#[test]
fn test_conformance_on_screen_windows_from_raw_keeps_complete_windows() {
    let bounds = WindowBounds {
        x: 1.0,
        y: 2.0,
        width: 10.0,
        height: 20.0,
    };
    let complete = crate::ffi::RawCgWindowInfo {
        window_number: Some(42),
        owner_pid: Some(501),
        layer: Some(1000),
        bounds: Some(bounds),
        title: Some("ignored".to_owned()),
    };
    let defaulted_layer = crate::ffi::RawCgWindowInfo {
        window_number: Some(43),
        owner_pid: Some(502),
        layer: None,
        bounds: Some(bounds),
        title: None,
    };
    let missing_number = crate::ffi::RawCgWindowInfo {
        window_number: None,
        owner_pid: Some(503),
        layer: Some(0),
        bounds: Some(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 5.0,
            height: 5.0,
        }),
        title: None,
    };
    let missing_pid = crate::ffi::RawCgWindowInfo {
        window_number: Some(44),
        owner_pid: None,
        layer: Some(0),
        bounds: None,
        title: None,
    };
    let missing_bounds = crate::ffi::RawCgWindowInfo {
        window_number: Some(45),
        owner_pid: Some(504),
        layer: Some(0),
        bounds: None,
        title: None,
    };
    let converted = super::on_screen_windows_from_raw(vec![
        complete,
        defaulted_layer,
        missing_number,
        missing_pid,
        missing_bounds,
    ]);
    assert_eq!(converted.len(), 2);
    assert_eq!(converted[0].window_id, 42);
    assert_eq!(converted[0].pid, 501);
    assert_eq!(converted[0].layer, 1000);
    assert_eq!(converted[0].frame, rect(1.0, 2.0, 10.0, 20.0));
    assert_eq!(converted[1].window_id, 43);
    assert_eq!(converted[1].layer, 0);
}

#[test]
fn test_conformance_decode_jpeg_rgba_decodes_an_encoded_block() {
    let pixels = vec![0_u8; 4 * 4 * 4];
    let encoded = crate::ffi::encode_jpeg_rgba(&pixels, 4, 4, 4, 4, 0.8).expect("encode");
    let (width, height, decoded) = super::decode_jpeg_rgba(&encoded).expect("decode");
    assert_eq!((width, height), (4, 4));
    assert_eq!(decoded.len(), pixels.len());
    let first = decoded[0];
    assert!(decoded.iter().all(|channel| *channel == first));
}

#[test]
fn test_conformance_system_bundle_id_for_a_non_app_pid_is_none() {
    let pid = i32::try_from(std::process::id()).expect("pid");
    assert_eq!(super::system_bundle_id(pid), None);
}
