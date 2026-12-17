// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for capture target selection.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;

use super::{select_app_target, select_display, select_panel_proxy_window, select_window_by_id};
use crate::capture::query::{ShareableDisplay, ShareableWindow};

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn window(window_id: u32, pid: i32, width: f64, height: f64) -> ShareableWindow {
    ShareableWindow {
        window_id,
        pid,
        bundle_id: Some("com.example.app".to_owned()),
        frame: rect(0.0, 0.0, width, height),
    }
}

fn display(display_id: u32, x: f64, width: f64) -> ShareableDisplay {
    ShareableDisplay {
        display_id,
        frame: rect(x, 0.0, width, 100.0),
        backing_scale: 1.0,
    }
}

#[test]
fn test_mode_selects_windows_panel_proxies_and_app_targets() {
    let windows = vec![
        window(7, 42, 100.0, 100.0),
        window(8, 42, 200.0, 100.0),
        window(9, 99, 400.0, 400.0),
    ];
    assert_eq!(select_window_by_id(&windows, 7), Ok(0));
    assert_eq!(
        select_window_by_id(&windows, 404),
        Err(CaptureError::Message("window 404 not found".to_owned()))
    );
    assert_eq!(select_panel_proxy_window(&windows, 8), Ok(1));
    assert_eq!(
        select_panel_proxy_window(&windows, 404),
        Err(CaptureError::Message(
            "panel proxy window 404 not found".to_owned()
        ))
    );
    assert_eq!(select_app_target(&windows, 42), Ok(1));
    assert_eq!(
        select_app_target(&windows, 404),
        Err(CaptureError::Message("no app for pid 404".to_owned()))
    );
}

#[test]
fn test_mode_select_display_prefers_maximal_overlap_and_handles_errors() {
    let displays = vec![display(1, 0.0, 100.0), display(2, 100.0, 200.0)];
    assert_eq!(
        select_display(&[], None),
        Err(CaptureError::Message("no display".to_owned()))
    );
    assert_eq!(
        select_display(&[], Some(rect(0.0, 0.0, 10.0, 10.0))),
        Err(CaptureError::Message("no display".to_owned()))
    );
    assert_eq!(select_display(&displays, None), Ok(0));
    assert_eq!(
        select_display(&displays, Some(rect(10.0, 10.0, 20.0, 20.0))),
        Ok(0)
    );
    assert_eq!(
        select_display(&displays, Some(rect(120.0, 10.0, 50.0, 50.0))),
        Ok(1)
    );
    assert!(select_display(&displays, Some(rect(500.0, 500.0, 10.0, 10.0))).is_ok());
}
