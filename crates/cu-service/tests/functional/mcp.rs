// SPDX-License-Identifier: MIT

//! RT54 functional selectors for the MCP stdio front-end.
//!
//! `mcp01_line_delimited_jsonrpc`: one response line per request line, a
//! JSON-RPC error for malformed input, EOF exits 0 and stdout carries only
//! protocol output.
//! `mcp02_twenty_one_tool_surface`: `tools/list` exposes the same active tool
//! names and input schemas as UDS, and `tools/call` returns the tool value in
//! the MCP `CallToolResult` envelope over the UDS client session.
//! `mcp03_tool_vs_transport_error`: tool failures and malformed arguments are
//! JSON-RPC results whose `CallToolResult` envelope carries the tool object with
//! `isError: true`; a transport refusal is a JSON-RPC error.

use std::collections::BTreeSet;
use std::io;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::thread;

use cu_core::paths::InstallPaths;
use cu_core::test_platform::TestPlatform;
use cu_core::tools::{list_apps, system_state};
use cu_core::uds::conn::Connection;
use cu_core::uds::token::Token;
use cu_service::mcp::client::UdsClient;
use cu_service::mcp::observe::{
    DEFAULT_MAX_ENTRIES, Decoration, ObservationStateTracker, ResetOutcome, Surface,
};
use cu_service::mcp::recording::{self, ELICITATION_CREATE, recording_tool_names};
use cu_service::mcp::server::{MCP_PROTOCOL_VERSION, run};
use serde_json::{Value, json};

const TOKEN: &str = "01234567-89ab-cdef-0123-456789abcdef";
const FAKE_SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";
const RECORDING_SESSION_ID: &str = "22222222-2222-4222-8222-222222222222";
const RECORDING_TASK_SESSION_ID: &str = "33333333-3333-4333-8333-333333333333";
const DEBUG_TAP: &str = "debug_tap";

type ReplyFn = fn(&Value) -> Value;

fn token_paths(root: &Path) -> Result<InstallPaths, Box<dyn std::error::Error>> {
    let paths = InstallPaths::new(root);
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;
    Ok(paths)
}

fn run_front_end(
    input: &str,
    paths: &InstallPaths,
) -> Result<(u8, String, String), Box<dyn std::error::Error>> {
    let mut client = UdsClient::connect(paths)?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );
    Ok((code, String::from_utf8(out)?, String::from_utf8(err)?))
}

fn parse_lines(out: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    out.lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn value_at(lines: &[Value], index: usize) -> Value {
    lines.get(index).cloned().unwrap_or(Value::Null)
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

fn assert_tool_response(
    line: &Value,
    expected_id: &str,
    expected_payload: &Value,
    expected_is_error: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(line["jsonrpc"], json!("2.0"));
    assert_eq!(line["id"], json!(expected_id));
    assert_eq!(line.get("error"), None);
    assert_tool_result(&line["result"], expected_payload, expected_is_error)
}

fn strip_descriptions(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("description");
            for child in object.values_mut() {
                strip_descriptions(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_descriptions(item);
            }
        }
        _ => {}
    }
}

fn expected_tool_names() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let artifact = crate::support::artifact()?;
    let methods = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder"))?;
    let names: Vec<String> = methods
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder item"))?;
    let keep_debug_tap = cu_core::tools::debug_tap::available();
    let mut names: Vec<String> = names
        .into_iter()
        .filter(|name| keep_debug_tap || name != DEBUG_TAP)
        .collect();
    names.extend(
        recording::recording_tool_names()
            .iter()
            .map(|name| (*name).to_owned()),
    );
    Ok(names)
}

fn expected_tool_count() -> usize {
    20 + usize::from(cu_core::tools::debug_tap::available())
        + recording::recording_tool_names().len()
}

fn tool_schemas_artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/tool-schemas.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn assert_tool_catalogue(tools: &[Value]) -> Result<(), Box<dyn std::error::Error>> {
    let expected_names = expected_tool_names()?;
    assert_eq!(tools.len(), expected_tool_count());
    assert_eq!(tools.len(), expected_names.len());
    let actual_names: Vec<String> = tools
        .iter()
        .map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| io::Error::other("tools/list item has no name"))?;
    assert_eq!(actual_names, expected_names);
    let artifact = tool_schemas_artifact()?;
    let schemas = artifact["schemas"]
        .as_array()
        .ok_or_else(|| io::Error::other("schemas"))?;
    for tool in tools {
        let object = tool
            .as_object()
            .ok_or_else(|| io::Error::other("tools/list item is not an object"))?;
        let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        let name = tool["name"]
            .as_str()
            .ok_or_else(|| io::Error::other("tools/list item has no name"))?;
        if recording::recording_tool_names().contains(&name) {
            assert_eq!(keys, BTreeSet::from(["name", "inputSchema"]));
            assert_eq!(tool["inputSchema"], json!({"type": "object"}));
            continue;
        }
        assert_eq!(keys, BTreeSet::from(["name", "description", "inputSchema"]));
        assert_eq!(
            tool["description"].as_str(),
            cu_core::tools::description_for(name)
        );
        let artifact_entry = schemas
            .iter()
            .find(|item| item["name"].as_str() == Some(name))
            .ok_or_else(|| io::Error::other(format!("missing artifact schema {name}")))?;
        let mut expected = artifact_entry["inputSchema"].clone();
        strip_descriptions(&mut expected);
        assert_eq!(tool["inputSchema"], expected);
    }
    Ok(())
}

fn tool_envelope(request: &Value, value: Value) -> Value {
    let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(true);
    let error_code = value
        .get("error_code")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let error = value
        .get("error")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let mut envelope = json!({
        "id": request.get("id").cloned().unwrap_or(Value::Null),
        "ok": ok,
        "request_id": request.get("request_id").cloned().unwrap_or(Value::Null),
        "session_id": request.get("session_id").cloned().unwrap_or(Value::Null),
        "value": value,
        "attachments": [],
    });
    if let Some(error_code) = error_code {
        envelope["error_code"] = json!(error_code);
    }
    if let Some(error) = error {
        envelope["error"] = json!(error);
    }
    envelope
}

fn list_apps_reply(request: &Value) -> Value {
    let arguments = request
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let value = match list_apps::Args::from_arguments(&arguments) {
        Ok(args) => list_apps::run(&TestPlatform::new(), &args).into_value(),
        Err(error) => list_apps::Result::failure(error).into_value(),
    };
    tool_envelope(request, value)
}

fn expected_list_apps_value() -> Value {
    let args = list_apps::Args {
        running_only: true,
        include_usage: false,
        sort_by_usage: false,
    };
    list_apps::run(&TestPlatform::new(), &args).into_value()
}

fn get_system_state_reply(request: &Value) -> Value {
    let arguments = request
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let registry = system_state::Registry::default();
    let owner = system_state::SubscriptionOwner::default();
    let value = system_state::get_reply(&registry, &owner, &arguments);
    tool_envelope(request, value)
}

fn mixed_reply(request: &Value) -> Value {
    let method = request.get("method").and_then(Value::as_str);
    if method == Some("unsubscribe_system_state") {
        json!({
            "id": request.get("id").cloned().unwrap_or(Value::Null),
            "ok": false,
            "error_code": "approval_required",
            "error": "approval_token is invalid or missing",
        })
    } else {
        get_system_state_reply(request)
    }
}

fn fake_response(request: &Value, reply: ReplyFn) -> Result<Value, String> {
    let kind = request.get("type").and_then(Value::as_str);
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    match kind {
        Some("hello") => {
            let protocol_ok =
                request.get("protocol").and_then(Value::as_str) == Some("ANTON-CU-UDS-1");
            let version_ok = request
                .get("versions")
                .and_then(Value::as_array)
                .is_some_and(|items| items.iter().any(|item| item.as_i64() == Some(1)));
            let token_ok = request.get("token").and_then(Value::as_str) == Some(TOKEN);
            if protocol_ok && version_ok && token_ok {
                Ok(json!({
                    "id": id,
                    "ok": true,
                    "protocol": "ANTON-CU-UDS-1",
                    "version": 1,
                    "session_id": FAKE_SESSION_ID,
                }))
            } else {
                Err(format!("invalid hello: {request}"))
            }
        }
        Some("invoke") => Ok(reply(request)),
        Some("admin") => Ok(reply(request)),
        _ => Err(format!("unexpected message: {request}")),
    }
}

fn serve_one(listener: UnixListener, reply: ReplyFn) -> Result<Vec<Value>, String> {
    let (stream, _) = listener
        .accept()
        .map_err(|error| format!("accept: {error}"))?;
    let mut connection = Connection::new(stream);
    let mut received = Vec::new();
    while let Ok(body) = connection.read_frame() {
        let request: Value =
            serde_json::from_slice(&body).map_err(|error| format!("request JSON: {error}"))?;
        received.push(request.clone());
        let response = fake_response(&request, reply)?;
        let bytes =
            serde_json::to_vec(&response).map_err(|error| format!("response JSON: {error}"))?;
        connection
            .send(&bytes)
            .map_err(|error| format!("send: {error}"))?;
    }
    Ok(received)
}

struct FakeService {
    handle: thread::JoinHandle<Result<Vec<Value>, String>>,
}

impl FakeService {
    fn start(socket: PathBuf, reply: ReplyFn) -> Result<Self, Box<dyn std::error::Error>> {
        let listener = UnixListener::bind(&socket)?;
        let handle = thread::spawn(move || serve_one(listener, reply));
        Ok(Self { handle })
    }

    fn join(self) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
        let joined = self
            .handle
            .join()
            .map_err(|_| io::Error::other("fake service thread panicked"))?;
        match joined {
            Ok(messages) => Ok(messages),
            Err(message) => Err(io::Error::other(message).into()),
        }
    }
}

fn invoked_methods(received: &[Value]) -> Vec<String> {
    received
        .iter()
        .filter(|message| message.get("type").and_then(Value::as_str) == Some("invoke"))
        .filter_map(|message| message["method"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn mcp01_line_delimited_jsonrpc() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = token_paths(root.path())?;
    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2024-11-05"},
    });
    let tools_list = json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list"});
    let input = format!("{initialize}\nnot json\n{tools_list}");

    // Act
    let (code, out, err) = run_front_end(&input, &paths)?;
    let lines = parse_lines(&out)?;

    // Assert
    assert_eq!(code, 0);
    assert_eq!(lines.len(), 3);
    assert_eq!(out.matches('\n').count(), 3);
    assert!(out.ends_with('\n'));
    assert!(!out.contains("anton-cu mcp:"));
    let first = value_at(&lines, 0);
    assert_eq!(first["jsonrpc"], json!("2.0"));
    assert_eq!(first["id"], json!(1));
    assert_eq!(
        first["result"]["protocolVersion"],
        json!(MCP_PROTOCOL_VERSION)
    );
    assert_eq!(
        first["result"]["capabilities"],
        json!({"tools": {}, "elicitation": {}})
    );
    assert_eq!(first["result"]["serverInfo"]["name"], json!("anton-cu"));
    assert_eq!(
        first["result"]["serverInfo"]["version"],
        json!(env!("CARGO_PKG_VERSION"))
    );
    let second = value_at(&lines, 1);
    assert_eq!(second["id"], Value::Null);
    assert_eq!(second["error"]["code"], json!(-32700));
    assert_eq!(second["error"]["message"], json!("Parse error"));
    let third = value_at(&lines, 2);
    assert_eq!(third["id"], json!("list"));
    assert_eq!(
        third["result"]["tools"].as_array().map(Vec::len),
        Some(expected_tool_count())
    );
    assert_eq!(err, "anton-cu mcp: parse error\n");
    Ok(())
}

#[test]
fn mcp02_twenty_one_tool_surface() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = token_paths(root.path())?;
    let service = FakeService::start(root.path().join("runtime.sock"), list_apps_reply)?;
    let input = format!(
        "{}\n{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        json!({
            "jsonrpc": "2.0",
            "id": "call",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {"running_only": true}},
        })
    );

    // Act
    let (code, out, err) = run_front_end(&input, &paths)?;
    let received = service.join()?;
    let lines = parse_lines(&out)?;

    // Assert
    assert_eq!(code, 0);
    assert_eq!(err, "");
    assert_eq!(lines.len(), 2);
    let list = value_at(&lines, 0);
    let tools = list["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_tool_catalogue(&tools)?;
    let call = value_at(&lines, 1);
    assert_eq!(call["jsonrpc"], json!("2.0"));
    assert_eq!(call["id"], json!("call"));
    assert_tool_result(&call["result"], &expected_list_apps_value(), false)?;
    assert_eq!(call.get("error"), None);
    assert_eq!(received.len(), 2);
    let hello = value_at(&received, 0);
    assert_eq!(hello["type"], json!("hello"));
    assert_eq!(hello["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(hello["versions"], json!([1]));
    assert_eq!(hello["token"], json!(TOKEN));
    let invoke = value_at(&received, 1);
    assert_eq!(invoke["type"], json!("invoke"));
    assert_eq!(invoke["method"], json!("list_apps"));
    assert_eq!(invoke["arguments"], json!({"running_only": true}));
    assert_eq!(invoke["session_id"], json!(FAKE_SESSION_ID));
    assert_eq!(invoke["deadline_ms"], json!(180_000));
    assert_eq!(invoke.get("approval_token"), None);
    assert_eq!(
        invoke["request_id"].as_str().map(str::is_empty),
        Some(false)
    );
    assert_eq!(invoke["id"], invoke["request_id"]);
    Ok(())
}

#[test]
fn mcp03_tool_vs_transport_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a fake UDS service serving a typed tool failure and a refusal.
    let root = tempfile::TempDir::new()?;
    let paths = token_paths(root.path())?;
    let service = FakeService::start(root.path().join("runtime.sock"), mixed_reply)?;
    let input = format!(
        "{}\n{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "get_system_state", "arguments": {}},
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "get_system_state", "arguments": "not-an-object"},
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "unsubscribe_system_state", "arguments": {"subscription_id": "x"}},
        })
    );

    // Act
    let (code, out, err) = run_front_end(&input, &paths)?;
    let received = service.join()?;
    let lines = parse_lines(&out)?;

    // Assert: the tool failure is an error envelope carrying the ok:false object.
    assert_eq!(code, 0);
    assert_eq!(lines.len(), 3);
    let tool_failure = value_at(&lines, 0);
    assert_eq!(tool_failure["id"], json!(1));
    assert_eq!(tool_failure.get("error"), None);
    assert_tool_result(
        &tool_failure["result"],
        &json!({
            "ok": false,
            "error": "get_system_state requires a valid subscription_id",
            "error_code": "invalid_arguments",
        }),
        true,
    )?;
    // Assert: malformed arguments are an error envelope and never cross UDS.
    let malformed = value_at(&lines, 1);
    assert_eq!(malformed["id"], json!(2));
    assert_eq!(malformed.get("error"), None);
    assert_tool_result(
        &malformed["result"],
        &json!({
            "ok": false,
            "error": "bad args: arguments must be an object",
            "error_code": "invalid_arguments",
        }),
        true,
    )?;
    // Assert: a transport refusal is a JSON-RPC error, not a tool result.
    let transport = value_at(&lines, 2);
    assert_eq!(transport["id"], json!(3));
    assert_eq!(transport.get("result"), None);
    assert_eq!(transport["error"]["code"], json!(-32000));
    assert_eq!(
        transport["error"]["message"],
        json!("approval_token is invalid or missing")
    );
    assert_eq!(
        transport["error"]["data"],
        json!({"error_code": "approval_required"})
    );
    assert_eq!(
        err,
        "anton-cu mcp: error -32000: approval_token is invalid or missing\n"
    );
    assert_eq!(
        invoked_methods(&received),
        vec![
            "get_system_state".to_owned(),
            "unsubscribe_system_state".to_owned()
        ]
    );

    // Arrange: no service socket exists, so a call cannot be served in-process.
    let down_root = tempfile::TempDir::new()?;
    let down_paths = token_paths(down_root.path())?;
    let down_input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "down",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let (down_code, down_out, down_err) = run_front_end(&down_input, &down_paths)?;
    let down_lines = parse_lines(&down_out)?;

    // Assert
    assert_eq!(down_code, 0);
    assert_eq!(down_lines.len(), 1);
    let down = value_at(&down_lines, 0);
    assert_eq!(down["id"], json!("down"));
    assert_eq!(down.get("result"), None);
    assert_eq!(down["error"]["code"], json!(-32000));
    assert_eq!(
        down["error"]["message"],
        json!("cannot connect to the runtime socket: NotFound")
    );
    assert_eq!(down["error"]["data"], json!({"error_code": "unavailable"}));
    assert_eq!(
        down_err,
        "anton-cu mcp: error -32000: cannot connect to the runtime socket: NotFound\n"
    );
    Ok(())
}

fn observation_state_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/mcp/observation-state-bound.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn decorate_range(tracker: &ObservationStateTracker, start: usize, end: usize) -> Vec<Decoration> {
    let mut decorations = Vec::new();
    let mut index = start;
    while index < end {
        let surface = Surface::new(format!("surface-{index}"));
        decorations.push(tracker.decorate(surface, json!({"surface": index})));
        index += 1;
    }
    decorations
}

fn repeated_surfaces(tracker: &ObservationStateTracker, observations: usize, surfaces: usize) {
    let mut index = 0;
    while index < observations {
        let surface = Surface::new(format!("surface-{}", index % surfaces));
        let _decoration = tracker.decorate(surface, json!({"observation": index}));
        index += 1;
    }
}

#[test]
fn mcp04_observation_state_bound() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = observation_state_fixture()?;
    let fixture_bound = fixture["observed"]["default_maxEntries"]
        .as_u64()
        .ok_or_else(|| io::Error::other("observed.default_maxEntries"))?;
    let bound = usize::try_from(fixture_bound)?;
    let tracker = ObservationStateTracker::new(FAKE_SESSION_ID);

    // Act
    let at_bound = decorate_range(&tracker, 0, bound);
    let len_at_bound = tracker.len();
    let over = tracker.decorate(Surface::new("surface-over"), json!({"over": true}));
    let len_after_eviction = tracker.len();
    let under_tracker = ObservationStateTracker::new(FAKE_SESSION_ID);
    let under = decorate_range(&under_tracker, 0, bound - 1);
    let probe = ObservationStateTracker::new(FAKE_SESSION_ID);
    repeated_surfaces(&probe, bound * 32, bound * 4);
    let probe_len = probe.len();
    let probe_revisions = probe.next_revision();
    let mismatch = tracker.reset("other-session");
    let after_mismatch = tracker.len();
    let cleared = tracker.reset(FAKE_SESSION_ID);

    // Assert
    assert_eq!(fixture_bound, 128);
    assert_eq!(DEFAULT_MAX_ENTRIES, bound);
    assert_eq!(tracker.max_entries(), bound);
    assert_eq!(tracker.session_id(), FAKE_SESSION_ID);
    assert_eq!(len_at_bound, bound);
    assert_eq!(at_bound.last().and_then(|item| item.evicted.as_ref()), None);
    assert_eq!(
        over.evicted.as_ref().map(|item| item.surface.as_str()),
        Some("surface-0")
    );
    assert_eq!(len_after_eviction, bound);
    assert_eq!(under_tracker.len(), bound - 1);
    assert_eq!(under.last().and_then(|item| item.evicted.as_ref()), None);
    assert_eq!(probe_len, bound);
    assert_eq!(probe_revisions, u64::try_from(bound * 32)?);
    assert_eq!(mismatch, ResetOutcome::SessionMismatch);
    assert_eq!(after_mismatch, bound);
    assert_eq!(cleared, ResetOutcome::Cleared { entries: bound });
    assert_eq!(tracker.len(), 0);
    Ok(())
}

fn join_lines(lines: &[Value]) -> String {
    let mut text = String::new();
    for line in lines {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text
}

fn recording_value(request: &Value) -> Value {
    let args = request.get("args").cloned().unwrap_or_else(|| json!({}));
    match request.get("op").and_then(Value::as_str) {
        Some("recording.start") => {
            if args.get("task_only").and_then(Value::as_bool) == Some(true) {
                json!({
                    "ok": true,
                    "session_id": RECORDING_TASK_SESSION_ID,
                    "started_at_ms": 1_001,
                })
            } else {
                json!({
                    "ok": true,
                    "session_id": RECORDING_SESSION_ID,
                    "started_at_ms": 1_000,
                })
            }
        }
        Some("recording.status") => json!({
            "ok": true,
            "state": "recording",
            "session_id": RECORDING_TASK_SESSION_ID,
            "started_at_ms": 1_001,
        }),
        Some("recording.stop") => json!({
            "ok": true,
            "session_id": args.get("session_id").cloned().unwrap_or(Value::Null),
            "started_at_ms": 1_001,
            "ended_at_ms": 2_000,
        }),
        _ => json!({"ok": false, "error": "unexpected recording op"}),
    }
}

fn recording_reply(request: &Value) -> Value {
    tool_envelope(request, recording_value(request))
}

fn recording_start_request(id: &str, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments},
    })
}

fn recording_consent_reply(id: &str, action: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {"action": action},
    })
}

fn expected_elicitation_request(id: &str, tool: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "elicitation/create",
        "params": {
            "message": format!("Allow {tool} to record the session?"),
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["accept", "decline", "cancel"],
                    },
                },
                "required": ["action"],
            },
        },
    })
}

fn expected_consent_denied() -> Value {
    json!({
        "ok": false,
        "error": "recording consent denied",
        "error_code": "consent_denied",
    })
}

fn assert_no_connection(listener: &UnixListener) {
    let outcome = listener.accept();
    assert!(
        matches!(outcome, Err(ref error) if error.kind() == io::ErrorKind::WouldBlock),
        "the recording front-end opened a UDS connection without consent"
    );
}

#[test]
fn mcp05_recording_tools_and_consent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the four frozen recording tool names and the consent method.
    let frozen_names = [
        "event_stream_start",
        "event_stream_status",
        "event_stream_stop",
        "event_stream_start_task",
    ];

    // Act: initialize and tools/list over a client that opens no socket.
    let list_root = tempfile::TempDir::new()?;
    let list_paths = token_paths(list_root.path())?;
    let list_input = join_lines(&[
        json!({"jsonrpc": "2.0", "id": "init", "method": "initialize", "params": {}}),
        json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list"}),
    ]);
    let (list_code, list_out, list_err) = run_front_end(&list_input, &list_paths)?;
    let list_lines = parse_lines(&list_out)?;

    // Assert: the front-end exposes the four frozen names and elicitation/create.
    assert_eq!(recording_tool_names(), frozen_names.as_slice());
    assert_eq!(ELICITATION_CREATE, "elicitation/create");
    assert_eq!(list_code, 0);
    assert_eq!(list_err, "");
    assert_eq!(list_lines.len(), 2);
    let init = value_at(&list_lines, 0);
    assert_eq!(init["id"], json!("init"));
    assert_eq!(
        init["result"]["capabilities"],
        json!({"tools": {}, "elicitation": {}})
    );
    let list = value_at(&list_lines, 1);
    assert_eq!(list["id"], json!("list"));
    let listed = list["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(listed.len(), expected_tool_count());
    let listed_tail: Vec<Value> = listed
        .iter()
        .skip(listed.len().saturating_sub(4))
        .cloned()
        .collect();
    assert_eq!(
        listed_tail,
        vec![
            json!({"name": "event_stream_start", "inputSchema": {"type": "object"}}),
            json!({"name": "event_stream_status", "inputSchema": {"type": "object"}}),
            json!({"name": "event_stream_stop", "inputSchema": {"type": "object"}}),
            json!({"name": "event_stream_start_task", "inputSchema": {"type": "object"}}),
        ]
    );

    // Arrange: a fake UDS service that records every admin op it receives.
    let accept_root = tempfile::TempDir::new()?;
    let accept_paths = token_paths(accept_root.path())?;
    let service = FakeService::start(accept_root.path().join("runtime.sock"), recording_reply)?;
    let accept_input = join_lines(&[
        recording_start_request("start", "event_stream_start", json!({"name": "demo"})),
        recording_consent_reply("consent-1", "accept"),
        recording_start_request(
            "task",
            "event_stream_start_task",
            json!({"name": "demo-task"}),
        ),
        recording_consent_reply("consent-2", "accept"),
        recording_start_request("status", "event_stream_status", json!({})),
        recording_start_request("stop", "event_stream_stop", json!({})),
    ]);

    // Act: two consented starts, then status and stop without consent.
    let (accept_code, accept_out, accept_err) = run_front_end(&accept_input, &accept_paths)?;
    let received = service.join()?;
    let accept_lines = parse_lines(&accept_out)?;

    // Assert: each start asks consent before its response; status and stop do not.
    assert_eq!(accept_code, 0);
    assert_eq!(accept_err, "");
    assert_eq!(accept_lines.len(), 6);
    assert_eq!(
        value_at(&accept_lines, 0),
        expected_elicitation_request("consent-1", "event_stream_start")
    );
    assert_tool_response(
        &value_at(&accept_lines, 1),
        "start",
        &json!({
            "ok": true,
            "session_id": RECORDING_SESSION_ID,
            "started_at_ms": 1_000,
        }),
        false,
    )?;
    assert_eq!(
        value_at(&accept_lines, 2),
        expected_elicitation_request("consent-2", "event_stream_start_task")
    );
    assert_tool_response(
        &value_at(&accept_lines, 3),
        "task",
        &json!({
            "ok": true,
            "session_id": RECORDING_TASK_SESSION_ID,
            "started_at_ms": 1_001,
        }),
        false,
    )?;
    assert_tool_response(
        &value_at(&accept_lines, 4),
        "status",
        &json!({
            "ok": true,
            "state": "recording",
            "session_id": RECORDING_TASK_SESSION_ID,
            "started_at_ms": 1_001,
        }),
        false,
    )?;
    assert_tool_response(
        &value_at(&accept_lines, 5),
        "stop",
        &json!({
            "ok": true,
            "session_id": RECORDING_TASK_SESSION_ID,
            "started_at_ms": 1_001,
            "ended_at_ms": 2_000,
        }),
        false,
    )?;
    assert_eq!(received.len(), 5);
    assert_eq!(value_at(&received, 0)["type"], json!("hello"));
    assert_eq!(
        value_at(&received, 1),
        json!({
            "type": "admin",
            "admin_version": 1,
            "id": "mcp-1",
            "session_id": FAKE_SESSION_ID,
            "op": "recording.start",
            "args": {"consent": true},
        })
    );
    assert_eq!(
        value_at(&received, 2),
        json!({
            "type": "admin",
            "admin_version": 1,
            "id": "mcp-2",
            "session_id": FAKE_SESSION_ID,
            "op": "recording.start",
            "args": {"consent": true, "task_only": true},
        })
    );
    assert_eq!(
        value_at(&received, 3),
        json!({
            "type": "admin",
            "admin_version": 1,
            "id": "mcp-3",
            "session_id": FAKE_SESSION_ID,
            "op": "recording.status",
            "args": {},
        })
    );
    assert_eq!(
        value_at(&received, 4),
        json!({
            "type": "admin",
            "admin_version": 1,
            "id": "mcp-4",
            "session_id": FAKE_SESSION_ID,
            "op": "recording.stop",
            "args": {"session_id": RECORDING_TASK_SESSION_ID},
        })
    );

    // Arrange: a nonblocking listener proves denial opens no UDS connection.
    let deny_root = tempfile::TempDir::new()?;
    let deny_paths = token_paths(deny_root.path())?;
    let listener = UnixListener::bind(deny_paths.runtime_socket())?;
    listener.set_nonblocking(true)?;
    let decline_start_input = join_lines(&[
        recording_start_request("start", "event_stream_start", json!({})),
        recording_consent_reply("consent-1", "decline"),
    ]);
    let decline_task_input = join_lines(&[
        recording_start_request("task", "event_stream_start_task", json!({})),
        recording_consent_reply("consent-1", "decline"),
    ]);
    let unanswered_input = join_lines(&[recording_start_request(
        "start",
        "event_stream_start",
        json!({}),
    )]);

    // Act: decline each start and close stdin before the consent answer.
    let (decline_code, decline_out, decline_err) =
        run_front_end(&decline_start_input, &deny_paths)?;
    let (task_code, task_out, task_err) = run_front_end(&decline_task_input, &deny_paths)?;
    let (eof_code, eof_out, eof_err) = run_front_end(&unanswered_input, &deny_paths)?;

    // Assert: every denied start asks consent and forwards nothing.
    assert_eq!(decline_code, 0);
    assert_eq!(task_code, 0);
    assert_eq!(eof_code, 0);
    assert_eq!(decline_err, "");
    assert_eq!(task_err, "");
    assert_eq!(eof_err, "");
    let decline_lines = parse_lines(&decline_out)?;
    assert_eq!(decline_lines.len(), 2);
    assert_eq!(
        value_at(&decline_lines, 0),
        expected_elicitation_request("consent-1", "event_stream_start")
    );
    assert_tool_response(
        &value_at(&decline_lines, 1),
        "start",
        &expected_consent_denied(),
        true,
    )?;
    let task_lines = parse_lines(&task_out)?;
    assert_eq!(task_lines.len(), 2);
    assert_eq!(
        value_at(&task_lines, 0),
        expected_elicitation_request("consent-1", "event_stream_start_task")
    );
    assert_tool_response(
        &value_at(&task_lines, 1),
        "task",
        &expected_consent_denied(),
        true,
    )?;
    let eof_lines = parse_lines(&eof_out)?;
    assert_eq!(eof_lines.len(), 2);
    assert_eq!(
        value_at(&eof_lines, 0),
        expected_elicitation_request("consent-1", "event_stream_start")
    );
    assert_tool_response(
        &value_at(&eof_lines, 1),
        "start",
        &expected_consent_denied(),
        true,
    )?;
    assert_no_connection(&listener);
    Ok(())
}
