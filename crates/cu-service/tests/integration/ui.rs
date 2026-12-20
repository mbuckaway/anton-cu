// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT71 OS-aware permission guidance over the frozen admin ops (`ui13`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_macos::permissions::{
    FullDiskAccessError, FullDiskAccessState, PermissionRuntime, PermissionSeams,
};
use cu_service::admin::{AdminContext, PreviewStore, route_op};
use serde_json::{Map, Value, json};

const ADMIN_RUNTIME_VERSION: &str = "ui13-runtime";

fn unused_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0).returning(|| Duration::ZERO);
    clock
}

fn runtime_seams(
    ax: bool,
    screen: bool,
    fda: Result<FullDiskAccessState, FullDiskAccessError>,
    os_version: (u32, u32),
) -> PermissionSeams {
    PermissionSeams {
        probe_ax: Arc::new(move || ax),
        probe_screen: Arc::new(move || screen),
        probe_fda: Arc::new(move || fda),
        clock: Arc::new(unused_clock()),
        sleeper: Arc::new(|_| {}),
        os_version: Arc::new(move || os_version),
        override_pane_verified: false,
    }
}

fn context<'a>(runtime: &'a PermissionRuntime, store: &'a PreviewStore) -> AdminContext<'a> {
    AdminContext {
        runtime_version: ADMIN_RUNTIME_VERSION,
        permissions: None,
        permission_runtime: Some(runtime),
        preview: store,
        watchdog_status: None,
        safari: None,
    }
}

fn args_object(args: Value) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("args".to_owned(), args);
    object
}

fn guide_reply(
    runtime: &PermissionRuntime,
    store: &PreviewStore,
) -> Result<Value, Box<dyn std::error::Error>> {
    let args = args_object(json!({"kind": "accessibility"}));
    Ok(route_op(
        "permissions.guide",
        &args,
        &context(runtime, store),
    )?)
}

fn assert_guide_variants(store: &PreviewStore) -> Result<(), Box<dyn std::error::Error>> {
    let legacy = PermissionRuntime::with_seams(runtime_seams(
        false,
        false,
        Ok(FullDiskAccessState::Absent),
        (27, 2),
    ));
    let legacy_reply = guide_reply(&legacy, store)?;
    assert_eq!(legacy_reply["ok"], json!(true));
    assert_eq!(legacy_reply["variant"], json!("legacy_accessibility"));
    assert_eq!(legacy_reply["pane"], json!("accessibility"));
    assert_eq!(
        legacy_reply["permissions"],
        json!({
            "accessibility": false,
            "screen_recording": false,
            "input_monitoring": "not_required",
            "full_disk_access": "absent",
        })
    );

    let unverified = PermissionRuntime::with_seams(runtime_seams(
        true,
        false,
        Ok(FullDiskAccessState::Granted),
        (27, 3),
    ));
    let unverified_reply = guide_reply(&unverified, store)?;
    assert_eq!(
        unverified_reply["variant"],
        json!("system_app_protection_override")
    );
    assert_eq!(unverified_reply["pane"], json!("privacy_and_security_root"));

    let verified = PermissionRuntime::with_seams(runtime_seams(
        true,
        true,
        Ok(FullDiskAccessState::Denied),
        (27, 4),
    ))
    .with_override_pane_verified(true);
    let verified_reply = guide_reply(&verified, store)?;
    assert_eq!(
        verified_reply["variant"],
        json!("system_app_protection_override")
    );
    assert_eq!(
        verified_reply["pane"],
        json!("system_app_protection_override")
    );

    assert!(!legacy_reply.to_string().contains("Bypass"));
    assert!(!unverified_reply.to_string().contains("Bypass"));
    assert!(!verified_reply.to_string().contains("Bypass"));
    Ok(())
}

fn assert_ensure_satisfied_and_fda_field(
    store: &PreviewStore,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime = PermissionRuntime::with_seams(runtime_seams(
        true,
        true,
        Ok(FullDiskAccessState::Granted),
        (27, 4),
    ));
    let with_fda = args_object(json!({
        "needs_ax": true,
        "needs_screen": true,
        "needs_fda": true,
        "timeout_ms": 1000,
    }));
    let with_fda_reply = route_op("permissions.ensure", &with_fda, &context(&runtime, store))?;
    assert_eq!(
        with_fda_reply,
        json!({
            "ok": true,
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": "not_required",
            "full_disk_access": "granted",
        })
    );

    let without_fda = args_object(json!({
        "needs_ax": true,
        "needs_screen": false,
        "timeout_ms": 1000,
    }));
    let without_fda_reply = route_op(
        "permissions.ensure",
        &without_fda,
        &context(&runtime, store),
    )?;
    assert_eq!(
        without_fda_reply,
        json!({
            "ok": true,
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": "not_required",
        })
    );
    assert!(!with_fda_reply.to_string().contains("Bypass"));
    assert!(!without_fda_reply.to_string().contains("Bypass"));
    Ok(())
}

fn assert_ensure_timeout_returns_current_values(
    store: &PreviewStore,
) -> Result<(), Box<dyn std::error::Error>> {
    let time = Arc::new(Mutex::new(Duration::ZERO));
    let clock_time = Arc::clone(&time);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(4)
        .returning(move || *clock_time.lock().expect("clock time lock"));
    let sleeps: Arc<Mutex<Vec<Duration>>> = Arc::new(Mutex::new(Vec::new()));
    let sleeper_time = Arc::clone(&time);
    let sleeper_sleeps = Arc::clone(&sleeps);
    let sleeper: Arc<dyn Fn(Duration) + Send + Sync> = Arc::new(move |duration| {
        sleeper_sleeps.lock().expect("sleep lock").push(duration);
        let mut guard = sleeper_time.lock().expect("clock time lock");
        *guard += duration;
    });
    let screen_calls = Arc::new(AtomicUsize::new(0));
    let screen_counter = Arc::clone(&screen_calls);
    let mut seams = runtime_seams(false, false, Ok(FullDiskAccessState::Absent), (27, 4));
    seams.probe_screen = Arc::new(move || screen_counter.fetch_add(1, Ordering::SeqCst) >= 1);
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    let runtime = PermissionRuntime::with_seams(seams);
    let args = args_object(json!({
        "needs_ax": true,
        "needs_screen": true,
        "timeout_ms": 1000,
    }));

    let reply = route_op("permissions.ensure", &args, &context(&runtime, store))?;

    assert_eq!(
        reply,
        json!({
            "ok": true,
            "accessibility": false,
            "screen_recording": true,
            "input_monitoring": "not_required",
        })
    );
    assert_eq!(
        sleeps.lock().expect("sleep lock").as_slice().to_vec(),
        vec![Duration::from_millis(500), Duration::from_millis(500)]
    );
    assert_eq!(screen_calls.load(Ordering::SeqCst), 3);
    assert!(!reply.to_string().contains("Bypass"));
    Ok(())
}

#[test]
fn ui13_permission_guidance() -> Result<(), Box<dyn std::error::Error>> {
    let store = PreviewStore::new();
    assert_guide_variants(&store)?;
    assert_ensure_satisfied_and_fda_field(&store)?;
    assert_ensure_timeout_returns_current_values(&store)?;
    Ok(())
}
