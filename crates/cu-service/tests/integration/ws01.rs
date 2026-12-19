// SPDX-License-Identifier: LicenseRef-Proprietary

//! The walking-skeleton gate: `hello`, `invoke list_apps` and a typed value.
//!
//! The test drives the real `anton-cu service` binary over the real socket.
//! It asserts the echoed ids, the frozen method list (20 by default, 21 with
//! `debug-tap`), the 14 capability keys and the typed `list_apps` value (`RE1` RT16).

use std::collections::BTreeSet;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};

use cu_core::uds::frame::FrameCodec;
use serde_json::{Value, json};

const PROTOCOL: &str = "ANTON-CU-UDS-1";
const CAPABILITY_COUNT: usize = 14;
/// The artifact's `debug_tap` position in `methodsInEnumOrder` (DEC-1).
const DEBUG_TAP_ENUM_INDEX: usize = 17;
/// The artifact's `methodsInEnumOrder` length.
const ARTIFACT_METHOD_COUNT: usize = 21;

/// A real service process on a temporary state root.
struct Service {
    child: Child,
    root: tempfile::TempDir,
}

impl Service {
    /// Spawn `anton-cu service` and wait for its start line.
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
        if line != "anton-cu runtime: listening on UDS\n" {
            return Err(io::Error::other(format!("unexpected start line: {line:?}")).into());
        }
        Ok(Self { child, root })
    }

    /// Return the runtime socket path.
    fn socket(&self) -> std::path::PathBuf {
        self.root.path().join("runtime.sock")
    }

    /// Return the runtime token text.
    fn token(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(
            self.root.path().join("runtime.token"),
        )?)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Send one JSON body as a length-prefixed frame.
fn send_value(stream: &mut UnixStream, value: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let body = serde_json::to_vec(value)?;
    let frame = FrameCodec::encode(&body)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

/// Read one length-prefixed frame as a JSON body.
fn read_value(stream: &mut UnixStream) -> Result<Value, Box<dyn std::error::Error>> {
    let body = FrameCodec::read_frame(stream)?;
    Ok(serde_json::from_slice(&body)?)
}

/// Read the frozen protocol artifact.
fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

/// Return the artifact method names for the active `debug-tap` feature state.
fn expected_methods(artifact: &Value) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let methods = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder"))?;
    if methods.len() != ARTIFACT_METHOD_COUNT {
        return Err(io::Error::other(format!(
            "methodsInEnumOrder has {} names, expected {ARTIFACT_METHOD_COUNT}",
            methods.len()
        ))
        .into());
    }
    if methods.get(DEBUG_TAP_ENUM_INDEX).and_then(Value::as_str) != Some("debug_tap") {
        return Err(io::Error::other("methodsInEnumOrder index 17 is not debug_tap").into());
    }
    if cfg!(feature = "debug-tap") {
        return Ok(methods.clone());
    }
    let mut release = methods.clone();
    release.remove(DEBUG_TAP_ENUM_INDEX);
    Ok(release)
}

/// Read the 0.7.10 hello capture.
fn capture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/hello-0.7.10.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

/// Build the expected capability map from the artifact.
///
/// The target default policy sets `requires_approval_token` to true
/// (D-25/RD-25); the source capture recorded false.
fn expected_capabilities(
    wire: &serde_json::Map<String, Value>,
    requires_approval_token: bool,
) -> Result<serde_json::Map<String, Value>, Box<dyn std::error::Error>> {
    let mut expected = serde_json::Map::new();
    for (key, value) in wire {
        if key.as_str() == "requires_approval_token" {
            continue;
        }
        let boolean = value
            .as_bool()
            .ok_or_else(|| io::Error::other(format!("wireCapabilities.{key} is not a boolean")))?;
        expected.insert(key.clone(), Value::Bool(boolean));
    }
    expected.insert(
        "requires_approval_token".to_owned(),
        Value::Bool(requires_approval_token),
    );
    Ok(expected)
}

#[test]
fn ws01_hello_invoke_list_apps() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let artifact = artifact()?;
    let capture = capture()?;
    let wire = artifact["wireCapabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("wireCapabilities"))?;
    let observed = capture["reply"]["capabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("reply.capabilities"))?;
    let expected = expected_capabilities(wire, true)?;
    let expected_keys: BTreeSet<String> = expected.keys().cloned().collect();
    let mut stream = UnixStream::connect(service.socket())?;
    let hello_request = json!({
        "type": "hello",
        "id": "ws01-hello",
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
    });

    // Act
    send_value(&mut stream, &hello_request)?;
    let hello = read_value(&mut stream)?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let invoke_request = json!({
        "type": "invoke",
        "id": "ws01-invoke",
        "request_id": "ws01-request",
        "session_id": session_id,
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 5_000,
    });
    send_value(&mut stream, &invoke_request)?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(hello["id"], json!("ws01-hello"));
    assert_eq!(hello["ok"], json!(true));
    assert_eq!(hello["protocol"], json!(PROTOCOL));
    assert_eq!(hello["version"], json!(1));
    assert_eq!(hello["runtime_version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(
        hello["observation_context"].as_str().map(str::len),
        Some(36)
    );
    let expected_methods = expected_methods(&artifact)?;
    assert_eq!(
        hello["methods"].as_array().map(Vec::len),
        Some(expected_methods.len())
    );
    assert_eq!(hello["methods"], Value::Array(expected_methods));
    assert_eq!(
        hello["capabilities"].as_object().map(serde_json::Map::len),
        Some(CAPABILITY_COUNT)
    );
    let capability_keys: BTreeSet<String> = hello["capabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("hello has no capabilities object"))?
        .keys()
        .cloned()
        .collect();
    assert_eq!(capability_keys, expected_keys);
    assert_eq!(observed["requires_approval_token"], json!(false));
    assert_eq!(hello["capabilities"], Value::Object(expected));
    assert_eq!(
        hello["capabilities"]["requires_approval_token"],
        json!(true)
    );
    assert_eq!(hello["capabilities"]["moves_real_pointer"], json!(false));
    assert_eq!(
        hello["capabilities"]["supports_audio_recording"],
        json!(false)
    );
    assert_eq!(hello["capabilities"]["supports_app_policy"], json!(false));
    assert_eq!(reply["id"], json!("ws01-invoke"));
    assert_eq!(reply["request_id"], json!("ws01-request"));
    assert_eq!(reply["session_id"], json!(session_id));
    assert_eq!(reply["ok"], json!(true));
    let value = reply["value"]
        .as_object()
        .ok_or_else(|| io::Error::other("the reply has no value object"))?;
    assert_eq!(value["ok"], json!(true));
    let apps = value["apps"]
        .as_array()
        .ok_or_else(|| io::Error::other("the value has no apps array"))?;
    let first = apps
        .first()
        .ok_or_else(|| io::Error::other("list_apps returned no apps"))?;
    let name = first["name"]
        .as_str()
        .ok_or_else(|| io::Error::other("the app has no name"))?;
    let bundle_id = first["bundle_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("the app has no bundle_id"))?;
    let pid = first["pid"]
        .as_i64()
        .ok_or_else(|| io::Error::other("the app has no pid"))?;
    let is_running = first["is_running"]
        .as_bool()
        .ok_or_else(|| io::Error::other("the app has no is_running"))?;
    assert_ne!(name, "", "the app name is not empty");
    assert_ne!(bundle_id, "", "the bundle id is not empty");
    assert!(pid >= 0, "pid 0 marks a not-running app");
    assert_eq!(is_running, pid > 0);
    Ok(())
}
