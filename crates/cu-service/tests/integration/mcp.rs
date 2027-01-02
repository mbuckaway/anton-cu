// SPDX-License-Identifier: MIT

//! `mcp07`: the MCP front-end crosses the real UDS socket.
//!
//! A real Unix-domain listener serves two front-end sessions. The first
//! front-end is dropped without a close to model a crash; the second runs the
//! full stdio loop over the same socket. The fake service computes `list_apps`
//! through the real `cu-core` tool with `TestPlatform`, checks the handshake
//! (`ANTON-CU-UDS-1`, version 1, the runtime token), supplies one session per
//! connection and enforces the service's strict positive `deadline_ms`.
//!
//! The front-end supplies the 180 s default only when the agent omits a
//! deadline; an explicit zero is forwarded for the service's `invalid_request`.

use std::collections::BTreeSet;
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Component, Path, PathBuf};
use std::thread;

use cu_core::paths::InstallPaths;
use cu_core::test_platform::TestPlatform;
use cu_core::tools::list_apps;
use cu_core::uds::conn::Connection;
use cu_core::uds::token::Token;
use cu_service::mcp::client::{ToolCall, ToolClient, UdsClient};
use cu_service::mcp::server::run;
use serde_json::{Value, json};

const TOKEN: &str = "01234567-89ab-cdef-0123-456789abcdef";
const DEFAULT_DEADLINE_MS: i64 = 180_000;

fn expected_list_apps_value() -> Value {
    let args = list_apps::Args::default();
    list_apps::run(&TestPlatform::new(), &args).into_value()
}

fn list_apps_value(request: &Value) -> Result<Value, String> {
    let arguments = request
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let args = list_apps::Args::from_arguments(&arguments)
        .map_err(|error| format!("arguments: {error}"))?;
    Ok(list_apps::run(&TestPlatform::new(), &args).into_value())
}

fn hello_ok(request: &Value) -> bool {
    let protocol_ok = request.get("protocol").and_then(Value::as_str) == Some("ANTON-CU-UDS-1");
    let version_ok = request
        .get("versions")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_i64() == Some(1)));
    let token_ok = request.get("token").and_then(Value::as_str) == Some(TOKEN);
    protocol_ok && version_ok && token_ok
}

fn serve_request(request: &Value, index: usize, session_id: &str) -> Result<Value, String> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    match request.get("type").and_then(Value::as_str) {
        Some("hello") => {
            if !hello_ok(request) {
                return Err(format!("invalid hello on connection {index}: {request}"));
            }
            Ok(json!({
                "id": id,
                "ok": true,
                "protocol": "ANTON-CU-UDS-1",
                "version": 1,
                "session_id": session_id,
            }))
        }
        Some("invoke") => {
            let supplied_session = request.get("session_id").and_then(Value::as_str);
            if supplied_session != Some(session_id) {
                return Err(format!("session mismatch on connection {index}: {request}"));
            }
            let deadline_ms = request
                .get("deadline_ms")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if deadline_ms <= 0 {
                return Ok(json!({
                    "id": id,
                    "ok": false,
                    "error_code": "invalid_request",
                    "error": "deadline_ms must be a positive integer",
                }));
            }
            let method = request.get("method").and_then(Value::as_str).unwrap_or("");
            if method != "list_apps" {
                return Err(format!("unexpected method on connection {index}: {method}"));
            }
            let value = list_apps_value(request)?;
            let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(true);
            Ok(json!({
                "id": id,
                "ok": ok,
                "request_id": request.get("request_id").cloned().unwrap_or(Value::Null),
                "session_id": session_id,
                "value": value,
                "attachments": [],
            }))
        }
        _ => Err(format!(
            "unexpected request on connection {index}: {request}"
        )),
    }
}

fn serve_connection(
    stream: UnixStream,
    index: usize,
    session_id: &str,
    records: &mut Vec<(usize, Value)>,
) -> Result<(), String> {
    let mut connection = Connection::new(stream);
    while let Ok(body) = connection.read_frame() {
        let request: Value =
            serde_json::from_slice(&body).map_err(|error| format!("request JSON: {error}"))?;
        records.push((index, request.clone()));
        let response = serve_request(&request, index, session_id)?;
        let bytes =
            serde_json::to_vec(&response).map_err(|error| format!("response JSON: {error}"))?;
        connection
            .send(&bytes)
            .map_err(|error| format!("send: {error}"))?;
    }
    Ok(())
}

fn serve_two(listener: UnixListener) -> Result<Vec<(usize, Value)>, String> {
    let mut records = Vec::new();
    for index in 0..2 {
        let session_id = format!("session-{}", index + 1);
        let (stream, _) = listener
            .accept()
            .map_err(|error| format!("accept: {error}"))?;
        serve_connection(stream, index, &session_id, &mut records)?;
    }
    Ok(records)
}

fn parse_lines(out: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    out.lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn record_at(records: &[(usize, Value)], index: usize) -> (usize, Value) {
    records
        .get(index)
        .cloned()
        .unwrap_or((usize::MAX, Value::Null))
}

fn call_tool_payload(result: &Value) -> Result<Value, Box<dyn std::error::Error>> {
    let object = result
        .as_object()
        .ok_or_else(|| io::Error::other("tools/call result is not an object"))?;
    let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(keys, BTreeSet::from(["content", "isError"]));
    let content = result["content"]
        .as_array()
        .ok_or_else(|| io::Error::other("CallToolResult content is not an array"))?;
    assert_eq!(content.len(), 1);
    let block = content[0]
        .as_object()
        .ok_or_else(|| io::Error::other("CallToolResult content block is not an object"))?;
    let block_keys: BTreeSet<&str> = block.keys().map(String::as_str).collect();
    assert_eq!(block_keys, BTreeSet::from(["type", "text"]));
    assert_eq!(block["type"], json!("text"));
    let text = block["text"]
        .as_str()
        .ok_or_else(|| io::Error::other("CallToolResult text is not a string"))?;
    Ok(serde_json::from_str(text)?)
}

fn assert_tool_result(
    result: &Value,
    expected_payload: &Value,
    expected_is_error: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let payload = call_tool_payload(result)?;
    assert_eq!(result["isError"], json!(expected_is_error));
    assert_eq!(&payload, expected_payload);
    Ok(())
}

#[test]
fn mcp07_mcp_over_uds() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real UDS listener and two sessions' worth of token state.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;
    let listener = UnixListener::bind(paths.runtime_socket())?;
    let server = thread::spawn(move || serve_two(listener));

    // Act: the first front-end calls once and drops without a close (a crash).
    let mut crashed = UdsClient::connect(&paths)?;
    let crashed_value = crashed.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: serde_json::Map::new(),
        deadline_ms: None,
    });
    drop(crashed);

    // Act: a second front-end loop continues over the same socket.
    let input = format!(
        "{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "default",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        }),
        json!({
            "jsonrpc": "2.0",
            "id": "zero",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}, "deadline_ms": 0},
        })
    );
    let mut client = UdsClient::connect(&paths)?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );
    drop(client);
    let records = server
        .join()
        .map_err(|_| io::Error::other("server thread panicked"))?
        .map_err(io::Error::other)?;
    let out_text = String::from_utf8(out)?;
    let err_text = String::from_utf8(err)?;
    let lines = parse_lines(&out_text)?;

    // Assert: the crashed session's call returned the real tool value over UDS.
    assert_eq!(
        crashed_value.map(|reply| reply.value),
        Ok(expected_list_apps_value())
    );
    // Assert: the surviving front-end got the default-deadline result and the
    // strict-service refusal for the explicit zero deadline.
    assert_eq!(code, 0);
    assert_eq!(lines.len(), 2);
    let default_reply = lines.first().cloned().unwrap_or(Value::Null);
    assert_eq!(default_reply["id"], json!("default"));
    assert_tool_result(&default_reply["result"], &expected_list_apps_value(), false)?;
    assert_eq!(default_reply.get("error"), None);
    let zero_reply = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(zero_reply["id"], json!("zero"));
    assert_eq!(zero_reply.get("result"), None);
    assert_eq!(zero_reply["error"]["code"], json!(-32000));
    assert_eq!(
        zero_reply["error"]["message"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(
        zero_reply["error"]["data"],
        json!({"error_code": "invalid_request"})
    );
    assert_eq!(
        err_text,
        "anton-cu mcp: error -32000: deadline_ms must be a positive integer\n"
    );
    assert!(!out_text.contains("anton-cu mcp:"));

    // Assert: the call crossed the real socket in two separate sessions.
    assert_eq!(records.len(), 5);
    let (first_index, first_hello) = record_at(&records, 0);
    assert_eq!(first_index, 0);
    assert_eq!(first_hello["type"], json!("hello"));
    assert_eq!(first_hello["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(first_hello["versions"], json!([1]));
    assert_eq!(first_hello["token"], json!(TOKEN));
    let (first_invoke_index, first_invoke) = record_at(&records, 1);
    assert_eq!(first_invoke_index, 0);
    assert_eq!(first_invoke["type"], json!("invoke"));
    assert_eq!(first_invoke["method"], json!("list_apps"));
    assert_eq!(first_invoke["session_id"], json!("session-1"));
    assert_eq!(first_invoke["deadline_ms"], json!(DEFAULT_DEADLINE_MS));
    let (second_index, second_hello) = record_at(&records, 2);
    assert_eq!(second_index, 1);
    assert_eq!(second_hello["type"], json!("hello"));
    assert_eq!(second_hello["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(second_hello["versions"], json!([1]));
    assert_eq!(second_hello["token"], json!(TOKEN));
    let (second_invoke_index, second_invoke) = record_at(&records, 3);
    assert_eq!(second_invoke_index, 1);
    assert_eq!(second_invoke["type"], json!("invoke"));
    assert_eq!(second_invoke["method"], json!("list_apps"));
    assert_eq!(second_invoke["session_id"], json!("session-2"));
    assert_eq!(second_invoke["deadline_ms"], json!(DEFAULT_DEADLINE_MS));
    let (zero_invoke_index, zero_invoke) = record_at(&records, 4);
    assert_eq!(zero_invoke_index, 1);
    assert_eq!(zero_invoke["type"], json!("invoke"));
    assert_eq!(zero_invoke["session_id"], json!("session-2"));
    assert_eq!(zero_invoke["deadline_ms"], json!(0));
    Ok(())
}

const TELEMETRY_FORBIDDEN_TOKENS: &[&str] = &[
    "cu_tool_call",
    "cu_service_start",
    "cu_service_alive",
    "X-MCS-AppKey",
    "gator.volces.com",
    "user_unique_id",
    "device_id",
    "mod telemetry",
];

const TELEMETRY_FORBIDDEN_DEPENDENCIES: &[&str] = &[
    "telemetry",
    "analytics",
    "sentry",
    "posthog",
    "mixpanel",
    "amplitude",
    "segment",
    "datadog",
    "reqwest",
    // `ureq` is not telemetry: RD-9 allows it only in cu-service::update for the
    // user-initiated release download; cu-core stays network-free (up06 asserts
    // the crate scoping).
    "hyper",
    "curl",
];

const TELEMETRY_SESSION_ID: &str = "22222222-2222-4222-8222-222222222222";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn collect_rust_sources(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if entry.file_name() != "tests" {
                collect_rust_sources(&path, out)?;
            }
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs")
            && path.file_name().and_then(|name| name.to_str()) != Some("tests.rs")
        {
            out.push(path);
        }
    }
    Ok(())
}

fn production_sources() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let crates = repo_root().join("crates");
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(crates)? {
        let src = entry?.path().join("src");
        if src.is_dir() {
            collect_rust_sources(&src, &mut sources)?;
        }
    }
    sources.sort();
    Ok(sources)
}

fn manifest_paths() -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let root = repo_root();
    let mut manifests = vec![root.join("Cargo.toml"), root.join("Cargo.lock")];
    for entry in std::fs::read_dir(root.join("crates"))? {
        let manifest = entry?.path().join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest);
        }
    }
    manifests.sort();
    Ok(manifests)
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn assert_telemetry_sources_absent() -> Result<(), Box<dyn std::error::Error>> {
    let sources = production_sources()?;
    assert!(!sources.is_empty(), "production sources were discovered");
    for path in &sources {
        let text = std::fs::read_to_string(path)?;
        for token in TELEMETRY_FORBIDDEN_TOKENS {
            assert!(
                !text.contains(token),
                "{} contains forbidden telemetry token {token}",
                path.display()
            );
        }
        for component in path.components() {
            if let Component::Normal(part) = component {
                let part = part.to_string_lossy();
                assert!(
                    !part.eq_ignore_ascii_case("telemetry"),
                    "{} has a forbidden telemetry path component",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

fn assert_telemetry_manifests_absent() -> Result<(), Box<dyn std::error::Error>> {
    for path in manifest_paths()? {
        let text = std::fs::read_to_string(&path)?.to_ascii_lowercase();
        for token in TELEMETRY_FORBIDDEN_DEPENDENCIES {
            assert!(
                !text.contains(token),
                "{} mentions forbidden dependency {token}",
                path.display()
            );
        }
    }
    Ok(())
}

fn assert_telemetry_binary_absent() -> Result<(), Box<dyn std::error::Error>> {
    let binary = std::fs::read(env!("CARGO_BIN_EXE_anton-cu"))?;
    for token in TELEMETRY_FORBIDDEN_TOKENS {
        assert!(
            !contains_bytes(&binary, token.as_bytes()),
            "the built binary contains forbidden telemetry token {token}"
        );
    }
    Ok(())
}

fn serve_telemetry_request(request: &Value) -> Result<Value, String> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    match request.get("type").and_then(Value::as_str) {
        Some("hello") => {
            if !hello_ok(request) {
                return Err(format!("invalid hello: {request}"));
            }
            Ok(json!({
                "id": id,
                "ok": true,
                "protocol": "ANTON-CU-UDS-1",
                "version": 1,
                "session_id": TELEMETRY_SESSION_ID,
            }))
        }
        Some("invoke") => Ok(json!({
            "id": id,
            "ok": true,
            "request_id": request.get("request_id").cloned().unwrap_or(Value::Null),
            "session_id": TELEMETRY_SESSION_ID,
            "value": {"ok": true, "apps": []},
            "attachments": [],
        })),
        _ => Err(format!("unexpected request: {request}")),
    }
}

fn serve_telemetry_probe(listener: UnixListener) -> Result<Vec<Value>, String> {
    let (stream, _) = listener
        .accept()
        .map_err(|error| format!("accept: {error}"))?;
    let mut connection = Connection::new(stream);
    let mut records = Vec::new();
    while let Ok(body) = connection.read_frame() {
        let request: Value =
            serde_json::from_slice(&body).map_err(|error| format!("request JSON: {error}"))?;
        records.push(request.clone());
        let response = serve_telemetry_request(&request)?;
        let bytes =
            serde_json::to_vec(&response).map_err(|error| format!("response JSON: {error}"))?;
        connection
            .send(&bytes)
            .map_err(|error| format!("send: {error}"))?;
    }
    Ok(records)
}

fn assert_protocol_lines_only(
    out_text: &str,
    lines: &[Value],
) -> Result<(), Box<dyn std::error::Error>> {
    assert!(out_text.ends_with('\n'));
    assert_eq!(out_text.matches('\n').count(), lines.len());
    assert!(!out_text.contains("anton-cu mcp:"));
    for line in lines {
        let object = line
            .as_object()
            .ok_or_else(|| io::Error::other("stdout line is not a JSON object"))?;
        assert_eq!(object.get("jsonrpc"), Some(&json!("2.0")));
        assert!(object.contains_key("id"));
        assert!(object.contains_key("result") || object.contains_key("error"));
        for key in object.keys() {
            assert!(
                matches!(key.as_str(), "jsonrpc" | "id" | "result" | "error"),
                "stdout carried non-protocol key {key}"
            );
        }
    }
    Ok(())
}

fn assert_no_telemetry_text(out_text: &str, err_text: &str) {
    let combined = format!("{out_text}{err_text}").to_ascii_lowercase();
    for token in TELEMETRY_FORBIDDEN_TOKENS {
        assert!(
            !combined.contains(&token.to_ascii_lowercase()),
            "stdout or stderr contained telemetry token {token}"
        );
    }
    for field in [
        "local_time_ms",
        "duration_ms",
        "error_code",
        "x-mcs-appkey",
        "appkey",
    ] {
        assert!(
            !combined.contains(field),
            "stdout or stderr contained telemetry field {field}"
        );
    }
    assert!(!combined.contains(&TOKEN.to_ascii_lowercase()));
}

fn assert_protocol_frame_keys(records: &[Value]) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(records.len(), 2);
    let hello = records.first().cloned().unwrap_or(Value::Null);
    assert_eq!(hello["type"], json!("hello"));
    let hello_keys: BTreeSet<&str> = hello
        .as_object()
        .ok_or_else(|| io::Error::other("hello frame is not an object"))?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        hello_keys,
        BTreeSet::from(["type", "id", "protocol", "versions", "token", "client_name",])
    );
    let invoke = records.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(invoke["type"], json!("invoke"));
    let invoke_keys: BTreeSet<&str> = invoke
        .as_object()
        .ok_or_else(|| io::Error::other("invoke frame is not an object"))?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        invoke_keys,
        BTreeSet::from([
            "type",
            "id",
            "request_id",
            "session_id",
            "method",
            "arguments",
            "deadline_ms",
        ])
    );
    for key in hello_keys.iter().chain(invoke_keys.iter()) {
        let lowered = key.to_ascii_lowercase();
        for forbidden in [
            "header",
            "events",
            "transport",
            "success",
            "duration_ms",
            "appkey",
            "aid",
        ] {
            assert_ne!(lowered, forbidden, "wire frame carried telemetry key {key}");
        }
    }
    Ok(())
}

#[test]
fn mcp06_no_tool_call_telemetry() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: first-party production sources, manifests and the built binary.
    // Act and assert: no telemetry dependency, module, event name or identifying header.
    assert_telemetry_sources_absent()?;
    assert_telemetry_manifests_absent()?;
    assert_telemetry_binary_absent()?;

    // Arrange: one live MCP session crossing a real UDS socket to a fake service.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;
    let listener = UnixListener::bind(paths.runtime_socket())?;
    let server = thread::spawn(move || serve_telemetry_probe(listener));
    let input = format!(
        "{}\n{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {},
        }),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({
            "jsonrpc": "2.0",
            "id": "call",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        }),
    );

    // Act: run the stdio loop to completion over the real socket.
    let mut client = UdsClient::connect(&paths)?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );
    drop(client);
    let records = server
        .join()
        .map_err(|_| io::Error::other("server thread panicked"))?
        .map_err(io::Error::other)?;
    let out_text = String::from_utf8(out)?;
    let err_text = String::from_utf8(err)?;
    let lines = parse_lines(&out_text)?;

    // Assert: stdout carries protocol lines only and no telemetry event or header.
    assert_eq!(code, 0);
    assert_eq!(err_text, "");
    assert_eq!(lines.len(), 3);
    assert_protocol_lines_only(&out_text, &lines)?;
    assert_no_telemetry_text(&out_text, &err_text);
    assert_protocol_frame_keys(&records)?;
    Ok(())
}
