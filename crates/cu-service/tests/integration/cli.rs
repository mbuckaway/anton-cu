// SPDX-License-Identifier: MIT

//! Integration tests for the `anton-cu` CLI and MCP attachment surface over a
//! real Unix-domain socket.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Output, Stdio};
use std::thread;

use cu_core::paths::InstallPaths;
use cu_core::uds::conn::Connection;
use cu_core::uds::token::Token;
use serde_json::{Value, json};

const TOKEN: &str = "01234567-89ab-cdef-0123-456789abcdef";
const SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";

type ServerHandle = thread::JoinHandle<Result<Vec<Value>, String>>;
type ServerParts = (ServerHandle, InstallPaths);

fn start_fake_server(
    root: &Path,
    responses: Vec<Value>,
) -> Result<ServerParts, Box<dyn std::error::Error>> {
    let paths = InstallPaths::new(root);
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;
    let listener = UnixListener::bind(paths.runtime_socket())?;
    let handle = thread::spawn(move || serve_one(listener, responses));
    Ok((handle, paths))
}

fn serve_one(listener: UnixListener, responses: Vec<Value>) -> Result<Vec<Value>, String> {
    let (stream, _) = listener
        .accept()
        .map_err(|error| format!("accept: {error}"))?;
    let mut connection = Connection::new(stream);
    let mut received = Vec::new();
    let mut responses = responses.into_iter();
    while let Ok(body) = connection.read_frame() {
        let request: Value =
            serde_json::from_slice(&body).map_err(|error| format!("request JSON: {error}"))?;
        received.push(request.clone());
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let response = if request.get("type").and_then(Value::as_str) == Some("hello") {
            hello_reply(&request, id)?
        } else {
            let mut response = responses.next().unwrap_or_else(|| {
                json!({
                    "ok": false,
                    "error_code": "invalid_request",
                    "error": "unexpected request",
                })
            });
            if let Some(object) = response.as_object_mut() {
                object.insert("id".to_owned(), id);
                object.entry("ok").or_insert_with(|| json!(true));
            }
            response
        };
        let bytes =
            serde_json::to_vec(&response).map_err(|error| format!("response JSON: {error}"))?;
        connection
            .send(&bytes)
            .map_err(|error| format!("send: {error}"))?;
    }
    Ok(received)
}

fn hello_reply(request: &Value, id: Value) -> Result<Value, String> {
    let protocol_ok = request.get("protocol").and_then(Value::as_str) == Some("ANTON-CU-UDS-1");
    let token_ok = request.get("token").and_then(Value::as_str) == Some(TOKEN);
    if !protocol_ok || !token_ok {
        return Err(format!("invalid hello: {request}"));
    }
    Ok(json!({
        "id": id,
        "ok": true,
        "protocol": "ANTON-CU-UDS-1",
        "version": 1,
        "session_id": SESSION_ID,
    }))
}

fn run_cli(
    args: &[&str],
    data_root: &Path,
    home: &Path,
    input: &str,
) -> Result<Output, Box<dyn std::error::Error>> {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .args(args)
        .env("ANTON_CU_DATA_DIR", data_root)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    Ok(child.wait_with_output()?)
}

fn join_server(handle: ServerHandle) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let joined = handle
        .join()
        .map_err(|_| io::Error::other("fake service thread panicked"))?;
    Ok(joined.map_err(io::Error::other)?)
}

fn assert_help_contains(help: &str, names: &[String]) {
    for name in names {
        assert!(help.contains(name), "--help omits {name}");
    }
}

fn attachment() -> Value {
    let shot =
        cu_core::attachment::top_level("aGVsbG8=", Some("shot-1")).expect("top-level attachment");
    serde_json::to_value(shot).unwrap_or(Value::Null)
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

#[test]
fn cli01_help_lists_tool_subcommands_and_session() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let mut expected: Vec<String> = cu_core::tools::registry::active_methods()
        .iter()
        .chain(cu_service::mcp::recording::recording_tool_names().iter())
        .map(|name| name.replace('_', "-"))
        .collect();
    expected.push("session".to_owned());

    // Act
    let output = run_cli(&["--help"], root.path(), home.path(), "")?;
    let stdout = String::from_utf8(output.stdout)?;

    // Assert
    assert_eq!(output.status.code(), Some(0));
    assert_help_contains(&stdout, &expected);
    Ok(())
}

#[test]
fn cli02_tool_call_writes_attachment_file_over_uds() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let attachments_dir = tempfile::TempDir::new()?;
    let reply = json!({
        "ok": true,
        "value": {"ok": true, "pid": 42},
        "attachments": [attachment()],
    });
    let (handle, _paths) = start_fake_server(root.path(), vec![reply])?;
    let dir_arg = attachments_dir.path().to_string_lossy().into_owned();

    // Act
    let output = run_cli(
        &[
            "get-app-state",
            "--pid",
            "42",
            "--json",
            "--attachment-dir",
            &dir_arg,
        ],
        root.path(),
        home.path(),
        "",
    )?;
    let records = join_server(handle)?;

    // Assert
    assert_eq!(output.status.code(), Some(0));
    let stdout: Value = serde_json::from_slice(&output.stdout)?;
    let written = attachments_dir.path().join("screenshot.jpg");
    assert_eq!(stdout["ok"], json!(true));
    assert_eq!(
        stdout["attachment_files"],
        json!([written.display().to_string()])
    );
    assert_eq!(std::fs::read(&written)?, b"hello".to_vec());
    assert_eq!(records.len(), 2);
    assert_eq!(records[1]["type"], json!("invoke"));
    assert_eq!(records[1]["method"], json!("get_app_state"));
    assert_eq!(records[1]["arguments"], json!({"pid": 42}));
    Ok(())
}

#[test]
fn cli03_session_executes_two_tools_on_one_connection() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let replies = vec![
        json!({"ok": true, "value": {"ok": true, "n": 1}}),
        json!({"ok": true, "value": {"ok": true, "n": 2}}),
    ];
    let (handle, _paths) = start_fake_server(root.path(), replies)?;

    // Act
    let output = run_cli(
        &["session", "--json"],
        root.path(),
        home.path(),
        "list-apps\nlist-windows\n",
    )?;
    let records = join_server(handle)?;

    // Assert
    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<Value> = String::from_utf8(output.stdout)?
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<Vec<Value>, _>>()?;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["n"], json!(1));
    assert_eq!(lines[1]["n"], json!(2));
    assert_eq!(records.len(), 3);
    assert_eq!(records[0]["type"], json!("hello"));
    assert_eq!(records[1]["method"], json!("list_apps"));
    assert_eq!(records[2]["method"], json!("list_windows"));
    assert_eq!(records[1]["session_id"], json!(SESSION_ID));
    assert_eq!(records[2]["session_id"], json!(SESSION_ID));
    Ok(())
}

#[test]
fn cli04_recording_start_without_consent_forwards_nothing() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange: a token file but no socket, so any forwarded call would fail
    // with a connection error instead of the consent refusal.
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;

    // Act
    let output = run_cli(&["event-stream-start"], root.path(), home.path(), "")?;

    // Assert
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr)?.trim(),
        "recording consent denied"
    );
    Ok(())
}

#[test]
fn cli05_mcp_surfaces_attachments_and_omits_empty_attachments()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let shot = attachment();
    let replies = vec![
        json!({
            "ok": true,
            "value": {"ok": true, "pid": 42},
            "attachments": [shot],
        }),
        json!({
            "ok": true,
            "value": {"ok": true, "apps": []},
            "attachments": [],
        }),
    ];
    let (handle, _paths) = start_fake_server(root.path(), replies)?;
    let input = format!(
        "{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "with-attachment",
            "method": "tools/call",
            "params": {"name": "get_app_state", "arguments": {"pid": 42}},
        }),
        json!({
            "jsonrpc": "2.0",
            "id": "without-attachment",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let output = run_cli(&["mcp"], root.path(), home.path(), &input)?;
    let records = join_server(handle)?;

    // Assert
    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<Value> = String::from_utf8(output.stdout)?
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<Vec<Value>, _>>()?;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["isError"], json!(false));
    let with_attachment = call_tool_payload(&lines[0]["result"])?;
    assert_eq!(
        with_attachment,
        json!({"ok": true, "pid": 42, "attachments": [attachment()]})
    );
    assert_eq!(
        with_attachment["attachments"][0]["data_base64"],
        json!("aGVsbG8=")
    );
    assert_eq!(lines[1]["result"]["isError"], json!(false));
    let without_attachment = call_tool_payload(&lines[1]["result"])?;
    assert_eq!(without_attachment, json!({"ok": true, "apps": []}));
    assert_eq!(without_attachment.get("attachments"), None);
    assert_eq!(records.len(), 3);
    Ok(())
}
