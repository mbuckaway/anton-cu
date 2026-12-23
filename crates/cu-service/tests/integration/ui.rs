// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT71 OS-aware permission guidance (`ui13`) and RT72 desktop-access toggle (`ui12`).

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cu_core::access::{DESKTOP_ACCESS_FILE, DESKTOP_ACCESS_VERSION};
use cu_core::clock::MockClock;
use cu_macos::permissions::{
    FullDiskAccessError, FullDiskAccessState, PermissionRuntime, PermissionSeams,
};
use cu_service::admin::{AdminContext, PreviewStore, route_op};
use serde_json::{Map, Value, json};

use crate::uds::{hello_request, send_message};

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
        stop: Arc::new(|| false),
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
        state_root: None,
        safari: None,
        recording: None,
        update: None,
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

/// The service start line.
const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// The bounded wait for the service socket and process exit.
const WAIT_TIMEOUT: Duration = Duration::from_secs(30);

/// The poll interval for the bounded wait.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// A live service process on a temporary state root with graceful shutdown.
struct LiveService {
    child: Option<Child>,
    root: tempfile::TempDir,
}

impl LiveService {
    fn start() -> Result<Self, Box<dyn std::error::Error>> {
        let root = tempfile::TempDir::new()?;
        let mut child = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
            .arg("service")
            .env("ANTON_CU_DATA_DIR", root.path())
            .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| io::Error::other("the child has no stderr"))?;
        let mut reader = BufReader::new(stderr);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line != START_LINE {
            return Err(io::Error::other(format!("unexpected start line: {line:?}")).into());
        }
        Ok(Self {
            child: Some(child),
            root,
        })
    }

    fn root(&self) -> &Path {
        self.root.path()
    }

    fn socket(&self) -> PathBuf {
        self.root.path().join("runtime.sock")
    }

    fn token(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(fs::read_to_string(self.root.path().join("runtime.token"))?)
    }

    fn approval(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(fs::read_to_string(
            self.root.path().join("runtime.approval"),
        )?)
    }

    fn terminate(&mut self) -> Result<ExitStatus, Box<dyn std::error::Error>> {
        let Some(mut child) = self.child.take() else {
            return Err(io::Error::other("the service is not running").into());
        };
        let kill = Command::new("kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status()?;
        if !kill.success() {
            return Err(io::Error::other("the kill command failed").into());
        }
        let deadline = Instant::now() + WAIT_TIMEOUT;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::other("the service did not exit").into());
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for LiveService {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status();
        let deadline = Instant::now() + WAIT_TIMEOUT;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL_INTERVAL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
            }
        }
    }
}

fn state_root_context<'a>(root: &'a Path, store: &'a PreviewStore) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "ui12-runtime",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: None,
        state_root: Some(root),
        safari: None,
        recording: None,
        update: None,
    }
}

fn invoke_request(
    session_id: &str,
    id: &str,
    request_id: &str,
    method: &str,
    approval: &str,
) -> Value {
    json!({
        "type": "invoke",
        "id": id,
        "request_id": request_id,
        "session_id": session_id,
        "method": method,
        "approval_token": approval,
        "arguments": {},
        "deadline_ms": 5000,
    })
}

#[test]
fn ui12_desktop_access_toggle() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a live service and the admin op against its state root.
    let mut service = LiveService::start()?;
    let store = PreviewStore::new();
    let context = state_root_context(service.root(), &store);

    // Act: turn desktop access off through the admin handler.
    let off = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": false})),
        &context,
    )?;

    // Assert: the reply and the 0600 versioned envelope match the contract.
    assert_eq!(off, json!({"ok": true, "enabled": false}));
    let path = service.root().join(DESKTOP_ACCESS_FILE);
    let metadata = fs::metadata(&path)?;
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    let raw: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let keys: BTreeSet<&str> = raw
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(keys, BTreeSet::from(["enabled", "updated_at", "version"]));
    assert_eq!(raw["version"], json!(DESKTOP_ACCESS_VERSION));
    assert_eq!(raw["enabled"], json!(false));
    assert!(matches!(
        raw["updated_at"].as_u64(),
        Some(updated_at) if updated_at > 0
    ));

    // Assert: status.get reports the persisted disabled state.
    let status_off = route_op("status.get", &Map::new(), &context)?;
    assert_eq!(
        status_off["desktop_access"],
        json!({"state": "available", "enabled": false})
    );

    // Act and assert: the live service refuses a desktop-driving tool and keeps
    // an observation tool available.
    let token = service.token()?;
    let approval = service.approval()?;
    let mut stream = UnixStream::connect(service.socket())?;
    let hello = send_message(&mut stream, &hello_request(&token))?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let click_off = send_message(
        &mut stream,
        &invoke_request(
            &session_id,
            "ui12-click-off",
            "ui12-req-off",
            "click",
            &approval,
        ),
    )?;
    let list_off = send_message(
        &mut stream,
        &invoke_request(
            &session_id,
            "ui12-list-off",
            "ui12-req-list-off",
            "list_apps",
            &approval,
        ),
    )?;
    assert_eq!(click_off["ok"], json!(false));
    assert_eq!(click_off["error_code"], json!("desktop_access_denied"));
    assert_eq!(
        click_off["error"],
        json!("desktop access is off; turn it on in Computer apps and try again")
    );
    assert_eq!(list_off["id"], json!("ui12-list-off"));
    assert_ne!(list_off["error_code"], json!("desktop_access_denied"));

    // Act and assert: toggling back on restores the desktop-driving gate.
    let on = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": true})),
        &context,
    )?;
    assert_eq!(on, json!({"ok": true, "enabled": true}));
    let status_on = route_op("status.get", &Map::new(), &context)?;
    assert_eq!(
        status_on["desktop_access"],
        json!({"state": "available", "enabled": true})
    );
    let launch_on = send_message(
        &mut stream,
        &invoke_request(
            &session_id,
            "ui12-launch-on",
            "ui12-req-launch-on",
            "launch_app",
            &approval,
        ),
    )?;
    assert_eq!(launch_on["id"], json!("ui12-launch-on"));
    assert_ne!(launch_on["error_code"], json!("desktop_access_denied"));

    // Assert: SIGTERM shuts the service down cleanly.
    let status = service.terminate()?;
    assert!(status.success(), "the service exits cleanly on SIGTERM");
    Ok(())
}
