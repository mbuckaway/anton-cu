// SPDX-License-Identifier: MIT

//! RT49 request-lifecycle selectors over the real socket and fake clock.
//!
//! `uds14_cancel`: a cancel requires a matching `request_id` and `session_id`;
//! a miss is `request_not_found` / `request is not in flight`, and a hit marks
//! the request cancelled with the first-wins stop stamp and replies
//! `error_code:"cancelled"`.
//! `uds17_deadline_expiry_once`: expiry closes the first-wins completion latch
//! before I/O, cancels the input request, emits one `deadline_exceeded` line
//! and replies six keys with the 79-byte text; reply and deadline cannot both
//! fire.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION};
use cu_core::attachment::encode_base64;
use cu_core::clock::MockClock;
use cu_core::test_platform::TestPlatform;
use cu_core::uds::cancel::{CancelOutcome, ERROR_CANCELLED, ERROR_NOT_IN_FLIGHT, cancel};
use cu_core::uds::conn::Connection;
use cu_core::uds::deadline::{
    Deadline, DeadlineOutcome, ERROR_CODE_DEADLINE_EXCEEDED, ERROR_DEADLINE_EXCEEDED,
    ERROR_DEADLINE_EXCEEDED_LEN, complete,
};
use cu_core::uds::dispatch::ProtocolError;
use cu_core::uds::frame::{FrameCodec, MAX_BODY};
use cu_core::uds::invoke::{InvokeRequest, Session, admit};
use cu_core::uds::json::RpcId;
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use cu_service::admin::{
    ADMIN_OPS, ADMIN_VERSION, AdminContext, AdminOp, ERROR_ARGS_MENU_BAR_ICON,
    ERROR_UNSUPPORTED_OP, FROZEN_ADMIN_OPS, LATER_ADMIN_OPS, PreviewStore, REASON_NOT_IMPLEMENTED,
    RuntimeStatus, SubsystemState, route_op, status_get,
};
use cu_service::watchdog::{
    ListenerHealth, REBIND_BASE_DELAY, REBIND_MAX_DELAY, REBIND_REASON_LISTEN_FD_INVALID,
    REBIND_REASON_PATH_MISSING_OR_REPLACED, RebindReason, SharedWatchdogStatus, SocketIdentity,
    TickOutcome, WATCHDOG_INTERVAL, Watchdog, WatchdogStatus, probe_listener, probe_with,
    rebind_delay, socket_identity,
};
use serde_json::{Map, Number, Value, json};

const PROTOCOL: &str = "ANTON-CU-UDS-1";
const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// A real service process on a temporary state root.
struct Service {
    child: Child,
    root: tempfile::TempDir,
}

impl Service {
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
        let _ = reader.read_line(&mut line)?;
        if line == START_LINE {
            Ok(Self { child, root })
        } else {
            Err(io::Error::other(format!("unexpected start line: {line:?}")).into())
        }
    }

    fn socket(&self) -> std::path::PathBuf {
        self.root.path().join("runtime.sock")
    }

    fn token(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(
            self.root.path().join("runtime.token"),
        )?)
    }

    fn approval(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(
            self.root.path().join("runtime.approval"),
        )?)
    }

    fn connect(&self) -> Result<UnixStream, Box<dyn std::error::Error>> {
        Ok(UnixStream::connect(self.socket())?)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn send_value(stream: &mut UnixStream, value: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let body = serde_json::to_vec(value)?;
    let frame = FrameCodec::encode(&body)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

fn read_value(stream: &mut UnixStream) -> Result<Value, Box<dyn std::error::Error>> {
    let body = FrameCodec::read_frame(stream)?;
    Ok(serde_json::from_slice(&body)?)
}

pub(crate) fn send_message(
    stream: &mut UnixStream,
    value: &Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    send_value(stream, value)?;
    read_value(stream)
}

pub(crate) fn hello_request(token: &str) -> Value {
    json!({
        "type": "hello",
        "id": "hello-lifecycle",
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
    })
}

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

fn mock_clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn response_keys() -> Vec<String> {
    vec![
        "error".to_owned(),
        "error_code".to_owned(),
        "id".to_owned(),
        "ok".to_owned(),
        "request_id".to_owned(),
        "session_id".to_owned(),
    ]
}

fn interruption_keys() -> Vec<String> {
    vec![
        "ax_ms".to_owned(),
        "capture_ms".to_owned(),
        "error_code".to_owned(),
        "method".to_owned(),
        "permission_ms".to_owned(),
        "queue_ms".to_owned(),
        "request_id".to_owned(),
        "stage".to_owned(),
    ]
}

fn cancelled_parts(
    outcome: CancelOutcome,
) -> Result<(Vec<u8>, String), Box<dyn std::error::Error>> {
    match outcome {
        CancelOutcome::Cancelled {
            reply,
            interruption,
        } => Ok((reply, interruption)),
        CancelOutcome::NotFound(error) => {
            Err(io::Error::other(format!("expected cancelled, got {error:?}")).into())
        }
    }
}

fn expired_parts(
    outcome: DeadlineOutcome,
) -> Result<(Vec<u8>, String), Box<dyn std::error::Error>> {
    match outcome {
        DeadlineOutcome::Expired {
            reply,
            interruption,
        } => Ok((reply, interruption)),
        other => Err(io::Error::other(format!("expected expired, got {other:?}")).into()),
    }
}

fn assert_refusal(reply: &Value, id: Value) {
    assert_eq!(reply["id"], id);
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("request_not_found"));
    assert_eq!(reply["error"], json!("request is not in flight"));
    assert_eq!(reply["error"], json!(ERROR_NOT_IN_FLIGHT));
    assert_eq!(ERROR_NOT_IN_FLIGHT.len(), 24);
    assert_eq!(keys_of(reply), vec!["error", "error_code", "id", "ok"]);
}

#[test]
fn uds14_cancel() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real service connection for the miss path.
    let service = Service::start()?;
    let token = service.token()?;
    let approval = service.approval()?;
    let mut stream = service.connect()?;
    let hello = send_message(&mut stream, &hello_request(&token))?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();

    // Act: unknown, wrong-session and absent-field cancels on the real socket.
    let unknown = send_message(
        &mut stream,
        &json!({
            "type": "cancel",
            "id": "cancel-unknown",
            "request_id": "req-missing",
            "session_id": session_id,
        }),
    )?;
    let wrong_session = send_message(
        &mut stream,
        &json!({
            "type": "cancel",
            "id": 8,
            "request_id": "req-missing",
            "session_id": "other-session",
        }),
    )?;
    let absent_fields = send_message(&mut stream, &json!({"type": "cancel", "id": 9}))?;
    let follow_up = send_message(
        &mut stream,
        &json!({
            "type": "invoke",
            "id": 10,
            "request_id": "req-after-cancel",
            "session_id": session_id,
            "method": "subscribe_system_state",
            "approval_token": approval,
            "arguments": {},
            "deadline_ms": 5000,
        }),
    )?;

    // Arrange: an admitted in-flight request over the core contract.
    let mut core = Session::new();
    core.authenticate("session-cancel".to_owned());
    let invoke = object_of(json!({
        "type": "invoke",
        "id": 1,
        "request_id": "req-hit",
        "session_id": "session-cancel",
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 1000,
    }));
    let request = admit(&mut core, &invoke)?;
    let clock = mock_clock_at(1234);
    let cancel_object = object_of(json!({
        "type": "cancel",
        "id": 7,
        "request_id": request.request_id,
        "session_id": "session-cancel",
    }));

    // Act: cancel the in-flight request and put the reply on a real socket.
    let outcome = cancel(
        &mut core,
        &RpcId::Number(Number::from(7)),
        &cancel_object,
        &clock,
    );
    let (reply_bytes, interruption) = cancelled_parts(outcome)?;
    let (server_socket, mut client_socket) = UnixStream::pair()?;
    let mut connection = Connection::new(server_socket);
    connection.send(&reply_bytes)?;
    let received = FrameCodec::read_frame(&mut client_socket)?;
    let reply: Value = serde_json::from_slice(&received)?;
    let line: Value = serde_json::from_str(&interruption)?;

    // Act: a second cancel misses once the latch closed.
    let mut second_clock = MockClock::new();
    second_clock.expect_now().times(0);
    let second = cancel(&mut core, &RpcId::Null, &cancel_object, &second_clock);

    // Assert: real-socket miss replies are typed and keep the connection open.
    assert_refusal(&unknown, json!("cancel-unknown"));
    assert_refusal(&wrong_session, json!(8));
    assert_refusal(&absent_fields, json!(9));
    assert_eq!(follow_up["ok"], json!(true));

    // Assert: the hit reply is the six-key cancelled envelope.
    assert_eq!(keys_of(&reply), response_keys());
    assert_eq!(reply["id"], json!(7));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-hit"));
    assert_eq!(reply["session_id"], json!("session-cancel"));
    assert_eq!(reply["error_code"], json!("cancelled"));
    assert_eq!(reply["error"], json!(ERROR_CANCELLED));
    assert_eq!(ERROR_CANCELLED, "runtime request cancelled");
    assert_eq!(ERROR_CANCELLED.len(), 25);

    // Assert: one interruption line with the frozen key set and reason.
    assert_eq!(keys_of(&line), interruption_keys());
    assert_eq!(line["request_id"], json!("req-hit"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("cancelled"));
    assert_eq!(line["stage"], json!("queue"));
    assert_eq!(line["queue_ms"], json!(0));
    assert_eq!(line["permission_ms"], json!(0));
    assert_eq!(line["ax_ms"], json!(0));
    assert_eq!(line["capture_ms"], json!(0));
    assert_eq!(interruption.matches('\n').count(), 1);

    // Assert: the first-wins stop stamp, completion latch and input cancel.
    assert_eq!(core.pending().len(), 1);
    assert!(core.pending().contains("req-hit"));
    assert!(!core.pending().is_in_flight("req-hit"));
    assert_eq!(
        core.pending().cancelled_reason("req-hit"),
        Some("cancelled")
    );
    assert_eq!(
        core.pending()
            .entry("req-hit")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(1234).as_nanos())
    );
    assert!(core.pending().had_interruption());
    assert!(
        core.pending()
            .input_session()
            .is_request_cancelled("req-hit")
    );
    assert_eq!(
        second,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    Ok(())
}

fn expiring_request(core: &mut Session, request_id: &str) -> Result<InvokeRequest, ProtocolError> {
    core.authenticate("session-deadline".to_owned());
    let invoke = object_of(json!({
        "type": "invoke",
        "id": 1,
        "request_id": request_id,
        "session_id": "session-deadline",
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 100,
    }));
    admit(core, &invoke)
}

#[test]
fn uds17_deadline_expiry_once() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: an admitted request with a 100 ms deadline.
    let mut core = Session::new();
    let request = expiring_request(&mut core, "req-expire")?;
    let deadline = Deadline::start(Duration::ZERO, request.deadline_ms);
    let expiry_clock = mock_clock_at(150);

    // Act: expiry wins the latch and its reply goes out over a real socket.
    let outcome = complete(
        core.pending_mut(),
        &RpcId::Number(Number::from(42)),
        &request,
        "session-deadline",
        &deadline,
        &expiry_clock,
    );
    let (reply_bytes, interruption) = expired_parts(outcome)?;
    let (server_socket, mut client_socket) = UnixStream::pair()?;
    let mut connection = Connection::new(server_socket);
    connection.send(&reply_bytes)?;
    let received = FrameCodec::read_frame(&mut client_socket)?;
    let reply: Value = serde_json::from_slice(&received)?;
    let line: Value = serde_json::from_str(&interruption)?;

    // Act: the timer and a late handler result both lose to the latch.
    let second_clock = mock_clock_at(5000);
    let second = complete(
        core.pending_mut(),
        &RpcId::Number(Number::from(42)),
        &request,
        "session-deadline",
        &deadline,
        &second_clock,
    );
    let late_handler_claimed = core.pending_mut().try_complete("req-expire");

    // Assert: six keys, ok false, the 79-byte text and the preserved id.
    assert_eq!(keys_of(&reply), response_keys());
    assert_eq!(reply["id"], json!(42));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-expire"));
    assert_eq!(reply["session_id"], json!("session-deadline"));
    assert_eq!(reply["error_code"], json!(ERROR_CODE_DEADLINE_EXCEEDED));
    assert_eq!(reply["error"], json!(ERROR_DEADLINE_EXCEEDED));
    assert_eq!(
        ERROR_DEADLINE_EXCEEDED,
        "runtime request deadline exceeded; if input started, re-observe before retrying"
    );
    assert_eq!(ERROR_DEADLINE_EXCEEDED.len(), ERROR_DEADLINE_EXCEEDED_LEN);
    assert_eq!(ERROR_DEADLINE_EXCEEDED_LEN, 79);
    assert_eq!(reply["error"].as_str().map(str::len), Some(79));

    // Assert: one deadline_exceeded interruption line with the frozen key set.
    assert_eq!(keys_of(&line), interruption_keys());
    assert_eq!(line["request_id"], json!("req-expire"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("deadline_exceeded"));
    assert_eq!(line["stage"], json!("queue"));
    assert_eq!(line["queue_ms"], json!(0));
    assert_eq!(line["permission_ms"], json!(0));
    assert_eq!(line["ax_ms"], json!(0));
    assert_eq!(line["capture_ms"], json!(0));
    assert_eq!(interruption.matches('\n').count(), 1);

    // Assert: the entry stays in place, completed, cancelled and stopped first-wins.
    assert_eq!(core.pending().len(), 1);
    assert!(core.pending().contains("req-expire"));
    assert!(!core.pending().is_in_flight("req-expire"));
    assert_eq!(
        core.pending()
            .entry("req-expire")
            .map(|entry| entry.completed()),
        Some(true)
    );
    assert_eq!(
        core.pending().cancelled_reason("req-expire"),
        Some("deadline_exceeded")
    );
    assert_eq!(
        core.pending()
            .entry("req-expire")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(150).as_nanos())
    );
    assert!(core.pending().had_interruption());
    assert!(
        core.pending()
            .input_session()
            .is_request_cancelled("req-expire")
    );
    assert_eq!(second, DeadlineOutcome::AlreadyCompleted);
    assert!(!late_handler_claimed);

    // Arrange: the other race order, where the handler reply wins first.
    let mut reply_core = Session::new();
    reply_core.authenticate("session-reply".to_owned());
    let reply_invoke = object_of(json!({
        "type": "invoke",
        "id": 1,
        "request_id": "req-reply",
        "session_id": "session-reply",
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 100,
    }));
    let reply_request = admit(&mut reply_core, &reply_invoke)?;
    let reply_deadline = Deadline::start(Duration::ZERO, reply_request.deadline_ms);
    let reply_claimed = reply_core.pending_mut().try_complete("req-reply");
    let reply_clock = mock_clock_at(5000);

    // Act: the deadline timer fires after the reply already completed.
    let late_deadline = complete(
        reply_core.pending_mut(),
        &RpcId::Null,
        &reply_request,
        "session-reply",
        &reply_deadline,
        &reply_clock,
    );

    // Assert: no second terminal outcome can fire.
    assert!(reply_claimed);
    assert_eq!(late_deadline, DeadlineOutcome::AlreadyCompleted);
    assert!(!reply_core.pending().had_interruption());
    assert_eq!(reply_core.pending().cancelled_reason("req-reply"), None);
    assert_eq!(
        reply_core
            .pending()
            .entry("req-reply")
            .and_then(|entry| entry.stopped_ns()),
        None
    );
    Ok(())
}

const MENU_OBSERVATION: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";
const MENU_RECORDING: &str = "0F0E0D0C-0B0A-4908-8706-050403020100";
const FINISH_CELL_ERROR: &str = "finish_cell requires a live menu owner and no in-flight requests";
const FINISHED_REFUSAL: &str = "owner and finished-cell connections cannot invoke tools";

fn menu_hello(id: &str, token: &str, owner: &str) -> Value {
    json!({
        "type": "hello",
        "id": id,
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
        "observation_context": MENU_OBSERVATION,
        "recording_task_id": MENU_RECORDING,
        "context_menu_owner": owner,
    })
}

fn invoke_cell(session_id: &str, approval: &str, id: &str, request_id: &str) -> Value {
    json!({
        "type": "invoke",
        "id": id,
        "request_id": request_id,
        "session_id": session_id,
        "method": "subscribe_system_state",
        "approval_token": approval,
        "arguments": {},
        "deadline_ms": 5000,
    })
}

fn adopt_session(
    service: &Service,
    token: &str,
    id: &str,
    owner_token: &str,
) -> Result<(UnixStream, String), Box<dyn std::error::Error>> {
    let mut stream = service.connect()?;
    let reply = send_message(&mut stream, &menu_hello(id, token, owner_token))?;
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("adopted hello has no session_id"))?
        .to_owned();
    Ok((stream, session_id))
}

fn wait_for_server_close(stream: &mut UnixStream) -> Result<bool, Box<dyn std::error::Error>> {
    let mut byte = [0_u8; 1];
    Ok(stream.read(&mut byte)? == 0)
}

fn finish_refusal(reply: &Value, id: Value) {
    assert_eq!(keys_of(reply), vec!["error", "error_code", "id", "ok"]);
    assert_eq!(reply["id"], id);
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!(FINISH_CELL_ERROR));
    assert_eq!(FINISH_CELL_ERROR.len(), 64);
}

fn finish_reply_ok(reply: &Value, id: Value, expected: bool) {
    assert_eq!(keys_of(reply), vec!["id", "ok"]);
    assert_eq!(reply["id"], id);
    assert_eq!(reply["ok"], json!(expected));
}

#[test]
fn uds13_finish_cell() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real service, a plain connection and an owner connection.
    let service = Service::start()?;
    let token = service.token()?;
    let approval = service.approval()?;
    let mut plain = service.connect()?;
    let plain_hello = send_message(&mut plain, &hello_request(&token))?;
    let plain_session = plain_hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let mut owner = service.connect()?;
    let owner_hello = send_message(&mut owner, &menu_hello("menu-owner", &token, "create"))?;
    let owner_token = owner_hello["context_menu_owner"]
        .as_str()
        .ok_or_else(|| io::Error::other("owner hello has no token"))?
        .to_owned();

    // Act: finish_cell without a live owner refuses and keeps the connection open.
    let no_owner = send_message(
        &mut plain,
        &json!({"type": "finish_cell", "id": "finish-none"}),
    )?;
    let plain_follow_up = send_message(
        &mut plain,
        &invoke_cell(&plain_session, &approval, "follow", "req-plain"),
    )?;

    // Act: a live owner handoff honours preserve_context_menu and blocks later invokes.
    let (mut preserved_stream, preserved_session) =
        adopt_session(&service, &token, "menu-preserve", &owner_token)?;
    let preserved = send_message(
        &mut preserved_stream,
        &json!({
            "type": "finish_cell",
            "id": 13,
            "preserve_context_menu": true,
        }),
    )?;
    let after_finish = send_message(
        &mut preserved_stream,
        &invoke_cell(
            &preserved_session,
            &approval,
            "after-finish",
            "req-after-finish",
        ),
    )?;
    let (mut cleared_stream, _cleared_session) =
        adopt_session(&service, &token, "menu-clear", &owner_token)?;
    let cleared = send_message(
        &mut cleared_stream,
        &json!({
            "type": "finish_cell",
            "id": "finish-false",
            "preserve_context_menu": false,
        }),
    )?;
    let (mut default_stream, _default_session) =
        adopt_session(&service, &token, "menu-default", &owner_token)?;
    let defaulted = send_message(
        &mut default_stream,
        &json!({"type": "finish_cell", "id": "finish-absent"}),
    )?;

    // Act: a non-boolean flag refuses, and a removed owner refuses the handoff.
    let (mut removed_stream, _removed_session) =
        adopt_session(&service, &token, "menu-removed", &owner_token)?;
    let bad_flag = send_message(
        &mut removed_stream,
        &json!({
            "type": "finish_cell",
            "id": "finish-bad-flag",
            "preserve_context_menu": "yes",
        }),
    )?;
    send_value(&mut owner, &json!({}))?;
    let owner_closed = wait_for_server_close(&mut owner)?;
    let removed_owner = send_message(
        &mut removed_stream,
        &json!({"type": "finish_cell", "id": "finish-removed"}),
    )?;

    // Assert: refusals carry the exact 64-byte message and the connection stays open.
    finish_refusal(&no_owner, json!("finish-none"));
    assert_eq!(plain_follow_up["ok"], json!(true));

    // Assert: preserve_context_menu is honoured in the two-key reply.
    finish_reply_ok(&preserved, json!(13), true);
    finish_reply_ok(&cleared, json!("finish-false"), false);
    finish_reply_ok(&defaulted, json!("finish-absent"), false);

    // Assert: a finished cell refuses later invokes.
    assert_eq!(
        keys_of(&after_finish),
        vec!["error", "error_code", "id", "ok"]
    );
    assert_eq!(after_finish["id"], json!("after-finish"));
    assert_eq!(after_finish["ok"], json!(false));
    assert_eq!(after_finish["error_code"], json!("invalid_request"));
    assert_eq!(after_finish["error"], json!(FINISHED_REFUSAL));
    assert_eq!(FINISHED_REFUSAL.len(), 55);

    // Assert: the bad flag and the removed owner both refuse with the 64-byte text.
    finish_refusal(&bad_flag, json!("finish-bad-flag"));
    assert!(owner_closed);
    finish_refusal(&removed_owner, json!("finish-removed"));
    Ok(())
}

const ADMIN_TIER_ERROR: &str = "admin requests require an admin-tier peer";
const ADMIN_TEST_RUNTIME: &str = "test-runtime";

fn admin_message(session_id: &str, id: Value, op: &str, args: Value) -> Value {
    json!({
        "type": "admin",
        "id": id,
        "admin_version": 1,
        "op": op,
        "session_id": session_id,
        "args": args,
    })
}

fn assert_admin_refusal(reply: &Value, id: &Value) {
    assert_eq!(keys_of(reply), vec!["error", "error_code", "id", "ok"]);
    assert_eq!(&reply["id"], id);
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!(ADMIN_TIER_ERROR));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
}

fn assert_admin_invalid_request(reply: &Value, id: &Value, message: &str) {
    assert_eq!(keys_of(reply), vec!["error", "error_code", "id", "ok"]);
    assert_eq!(&reply["id"], id);
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(&reply["error"], &json!(message));
}

fn send_tool_tier_op_matrix(
    stream: &mut UnixStream,
    session_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    for (index, op) in ADMIN_OPS.iter().enumerate() {
        let id = json!(format!("admin-op-{index}"));
        let reply = send_message(
            stream,
            &admin_message(session_id, id.clone(), op, json!({})),
        )?;
        assert_admin_refusal(&reply, &id);
    }
    Ok(())
}

fn send_tool_tier_refusal_paths(
    stream: &mut UnixStream,
    session_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let unknown_id = json!("admin-unknown-op");
    let unknown = send_message(
        stream,
        &admin_message(session_id, unknown_id.clone(), "bogus.admin.op", json!({})),
    )?;
    assert_admin_refusal(&unknown, &unknown_id);

    let later_id = json!("admin-later-op");
    let later = send_message(
        stream,
        &admin_message(session_id, later_id.clone(), "settings.get", json!({})),
    )?;
    assert_admin_refusal(&later, &later_id);

    let missing_args_id = json!("admin-missing-args");
    let missing_args = send_message(
        stream,
        &json!({
            "type": "admin",
            "id": missing_args_id.clone(),
            "admin_version": 1,
            "op": "status.get",
            "session_id": session_id,
        }),
    )?;
    assert_admin_refusal(&missing_args, &missing_args_id);

    let preview_args_id = json!("admin-preview-args");
    let preview_args = send_message(
        stream,
        &admin_message(
            session_id,
            preview_args_id.clone(),
            "preview.get",
            json!({"session_id": 7}),
        ),
    )?;
    assert_admin_refusal(&preview_args, &preview_args_id);

    let follow_id = json!("admin-follow-up");
    let follow = send_message(
        stream,
        &admin_message(session_id, follow_id.clone(), "status.get", json!({})),
    )?;
    assert_admin_refusal(&follow, &follow_id);
    Ok(())
}

fn send_admin_envelope_validation(
    stream: &mut UnixStream,
    session_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let missing_version_id = json!("admin-missing-version");
    let missing_version = send_message(
        stream,
        &json!({
            "type": "admin",
            "id": missing_version_id.clone(),
            "op": "status.get",
            "session_id": session_id,
            "args": {},
        }),
    )?;
    assert_admin_invalid_request(
        &missing_version,
        &missing_version_id,
        "admin_version must be 1",
    );

    let bad_version_id = json!("admin-bad-version");
    let bad_version = send_message(
        stream,
        &json!({
            "type": "admin",
            "id": bad_version_id.clone(),
            "admin_version": 2,
            "op": "status.get",
            "session_id": session_id,
            "args": {},
        }),
    )?;
    assert_admin_invalid_request(&bad_version, &bad_version_id, "admin_version must be 1");

    let mismatch_id = json!("admin-session-mismatch");
    let mismatch = send_message(
        stream,
        &json!({
            "type": "admin",
            "id": mismatch_id.clone(),
            "admin_version": 1,
            "op": "status.get",
            "session_id": "not-the-session",
            "args": {},
        }),
    )?;
    assert_admin_invalid_request(&mismatch, &mismatch_id, "session_id does not match");
    Ok(())
}

fn unlanded_admin_value(op: &str) -> Value {
    json!({
        "ok": false,
        "op": op,
        "state": SubsystemState::Unavailable.as_str(),
        "reason": REASON_NOT_IMPLEMENTED,
        "error": format!("{op} is not implemented in this runtime"),
    })
}

fn assert_admin_op_table_routes(
    platform: &TestPlatform,
    preview: &PreviewStore,
) -> Result<Value, Box<dyn std::error::Error>> {
    let context = AdminContext {
        runtime_version: ADMIN_TEST_RUNTIME,
        permissions: Some(platform),
        permission_runtime: None,
        preview,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let empty = Map::new();

    let status = route_op("status.get", &empty, &context)?;
    assert_eq!(
        status,
        json!({
            "ok": true,
            "runtime_version": ADMIN_TEST_RUNTIME,
            "status": "listening",
            "permissions": {
                "state": "available",
                "accessibility": true,
                "screen_recording": true,
                "input_monitoring": "not_required",
            },
            "desktop_access": {"state": "unknown"},
            "agents": {"state": "unknown"},
            "recording": {"state": "idle"},
            "update": {"state": "unknown"},
        })
    );

    let mut preview_message = Map::new();
    preview_message.insert("args".to_owned(), json!({"session_id": "s1"}));
    let preview_reply = route_op("preview.get", &preview_message, &context)?;
    assert_eq!(
        preview_reply,
        json!({
            "ok": true,
            "state": "live",
            "frame_base64": encode_base64(&[0xFF, 0xD8, 1]),
        })
    );

    for op in ADMIN_OPS {
        if matches!(*op, "status.get" | "preview.get") {
            continue;
        }
        assert_eq!(route_op(op, &empty, &context)?, unlanded_admin_value(op));
    }
    for op in LATER_ADMIN_OPS {
        let value = route_op(op, &empty, &context)?;
        if op.starts_with("settings.") {
            assert_eq!(value, unlanded_admin_value(op));
        } else {
            assert_eq!(value["reason"], json!("safari_unavailable"));
        }
    }
    assert_eq!(
        route_op("bogus.admin.op", &empty, &context),
        Err(ProtocolError::invalid_request(ERROR_UNSUPPORTED_OP))
    );
    assert_eq!(ADMIN_VERSION, 1);
    assert_eq!(ADMIN_OPS.len(), 11);
    assert_eq!(FROZEN_ADMIN_OPS.len(), 16);
    assert!(!FROZEN_ADMIN_OPS.contains(&"mcp.safari.enable"));
    assert_eq!(
        route_op("mcp.safari.enable", &empty, &context),
        Err(ProtocolError::invalid_request(ERROR_UNSUPPORTED_OP))
    );
    assert_eq!(AdminOp::parse("status.get"), Some(AdminOp::StatusGet));
    assert_eq!(AdminOp::parse("mcp.safari.enable"), None);
    assert_eq!(AdminOp::parse("bogus.admin.op"), None);
    Ok(status)
}

fn assert_admin_envelope_over_socket(status: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let envelope = ResultEnvelope::from_value(RpcId::Null, status.clone());
    let PrepareOutcome::Body { body, .. } = prepare(&envelope, MAX_BODY) else {
        return Err(io::Error::other("the status envelope exceeded the frame cap").into());
    };
    let (server_socket, mut client_socket) = UnixStream::pair()?;
    let mut connection = Connection::new(server_socket);
    connection.send(&body)?;
    let received = FrameCodec::read_frame(&mut client_socket)?;
    let reply: Value = serde_json::from_slice(&received)?;
    assert_eq!(keys_of(&reply), vec!["attachments", "id", "ok", "value"]);
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"], status.clone());
    Ok(())
}

#[test]
fn uds33_admin_messages() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real service whose unsigned test peer is admitted at the tool tier.
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let hello = send_message(&mut stream, &hello_request(&token))?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();

    // Act and assert: the tool-tier peer is refused every op and every reply path.
    send_tool_tier_op_matrix(&mut stream, &session_id)?;
    send_tool_tier_refusal_paths(&mut stream, &session_id)?;
    send_admin_envelope_validation(&mut stream, &session_id)?;

    // Arrange: the admin-tier table behind the gate with the fake platform and a live frame.
    let platform = TestPlatform::new();
    let preview = PreviewStore::new();
    preview.start_session("s1");
    assert!(preview.put_frame("s1", vec![0xFF, 0xD8, 1]));

    // Act and assert: status.get, preview.get, the unlanded ops and the unknown op.
    let status = assert_admin_op_table_routes(&platform, &preview)?;
    assert_admin_envelope_over_socket(&status)?;
    Ok(())
}

fn settings_route_context<'a>(root: &'a Path, store: &'a PreviewStore) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "settings-runtime",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: Some(root),
        safari: None,
        recording: None,
        update: None,
    }
}

fn settings_route_args(args: Value) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("args".to_owned(), args);
    object
}

#[test]
fn settings_get_set() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real temporary state root behind route_op.
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_route_context(root.path(), &store);
    let path = root.path().join(SETTINGS_FILE);

    // Act: read defaults, then write both fields and read back.
    let initial = route_op("settings.get", &Map::new(), &context)?;
    assert!(!path.exists());
    let written = route_op(
        "settings.set",
        &settings_route_args(json!({"launch_at_login": false, "menu_bar_icon": "grid"})),
        &context,
    )?;
    let read_back = route_op("settings.get", &Map::new(), &context)?;

    // Assert: reply shape, 0600 file contents and persistence across calls.
    assert_eq!(
        initial,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "shield",
            "recording_limit_s": 1800,
        })
    );
    let expected = json!({
        "ok": true,
        "launch_at_login": false,
        "menu_bar_icon": "grid",
        "recording_limit_s": 1800,
    });
    assert_eq!(written, expected);
    assert_eq!(read_back, expected);
    assert_eq!(
        keys_of(&written),
        vec![
            "launch_at_login",
            "menu_bar_icon",
            "ok",
            "recording_limit_s"
        ]
    );
    assert_eq!(
        std::fs::metadata(&path)?.permissions().mode() & 0o777,
        0o600
    );
    let raw: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(
        raw,
        json!({
            "version": SETTINGS_VERSION,
            "launch_at_login": false,
            "menu_bar_icon": "grid",
        })
    );
    Ok(())
}

#[test]
fn settings_partial_merge() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: seed settings.json with a recording limit and launch preference.
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_route_context(root.path(), &store);
    let path = root.path().join(SETTINGS_FILE);
    std::fs::write(
        &path,
        br#"{"version":1,"recording_limit_s":60,"launch_at_login":true}"#,
    )?;

    // Act: set only the icon, then only the launch preference, then reject a bad icon.
    let icon_reply = route_op(
        "settings.set",
        &settings_route_args(json!({"menu_bar_icon": "a-mark"})),
        &context,
    )?;
    let after_icon: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    let launch_reply = route_op(
        "settings.set",
        &settings_route_args(json!({"launch_at_login": false})),
        &context,
    )?;
    let final_read = route_op("settings.get", &Map::new(), &context)?;
    let rejected = route_op(
        "settings.set",
        &settings_route_args(json!({"menu_bar_icon": "sparkle"})),
        &context,
    );

    // Assert: each partial write preserves recording_limit_s and the other field.
    assert_eq!(
        icon_reply,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "a-mark",
            "recording_limit_s": 60,
        })
    );
    assert_eq!(
        after_icon,
        json!({
            "version": SETTINGS_VERSION,
            "recording_limit_s": 60,
            "launch_at_login": true,
            "menu_bar_icon": "a-mark",
        })
    );
    let expected = json!({
        "ok": true,
        "launch_at_login": false,
        "menu_bar_icon": "a-mark",
        "recording_limit_s": 60,
    });
    assert_eq!(launch_reply, expected);
    assert_eq!(final_read, expected);
    assert_eq!(
        rejected,
        Err(ProtocolError::invalid_request(ERROR_ARGS_MENU_BAR_ICON))
    );
    assert_eq!(
        std::fs::metadata(&path)?.permissions().mode() & 0o777,
        0o600
    );
    let raw: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(
        raw,
        json!({
            "version": SETTINGS_VERSION,
            "recording_limit_s": 60,
            "launch_at_login": false,
            "menu_bar_icon": "a-mark",
        })
    );
    Ok(())
}

const NSXPC_FORBIDDEN_TOKENS: &[&str] = &[
    "NSXPC",
    "xpc_connection",
    "xpc_main",
    "xpc_service",
    "bootstrap_register",
    "bootstrap_check_in",
    "bootstrap_look_up",
    "ai.kimi.cu.service",
    "mod xpc",
];

const TELEMETRY_FORBIDDEN_TOKENS: &[&str] = &[
    "cu_service_start",
    "cu_service_alive",
    "cu_tool_call",
    "mod telemetry",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn collect_production_sources(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if entry.file_name() != "tests" {
                collect_production_sources(&path, out)?;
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
        let entry = entry?;
        let src = entry.path().join("src");
        if src.is_dir() {
            collect_production_sources(&src, &mut sources)?;
        }
    }
    sources.sort();
    Ok(sources)
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn assert_tokens_absent_from_sources(tokens: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    for path in production_sources()? {
        let text = std::fs::read_to_string(&path)?;
        for token in tokens {
            assert!(
                !text.contains(token),
                "{} contains forbidden token {token}",
                path.display()
            );
        }
    }
    Ok(())
}

fn assert_tokens_absent_from_binary(tokens: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let binary = std::fs::read(env!("CARGO_BIN_EXE_anton-cu"))?;
    for token in tokens {
        assert!(
            !contains_bytes(&binary, token.as_bytes()),
            "the built binary contains forbidden token {token}"
        );
    }
    Ok(())
}

fn assert_source_paths_avoid_component(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    for path in production_sources()? {
        for component in path.components() {
            if let Component::Normal(part) = component {
                let part = part.to_string_lossy();
                assert!(
                    !part.eq_ignore_ascii_case(name),
                    "{} has forbidden path component {name}",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

fn assert_manifests_avoid(needle: &str) -> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let mut manifests = vec![root.join("Cargo.toml")];
    for entry in std::fs::read_dir(root.join("crates"))? {
        let manifest = entry?.path().join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest);
        }
    }
    let needle = needle.to_ascii_lowercase();
    for manifest in manifests {
        let text = std::fs::read_to_string(&manifest)?.to_ascii_lowercase();
        assert!(
            !text.contains(&needle),
            "{} mentions forbidden token {needle}",
            manifest.display()
        );
    }
    Ok(())
}

fn assert_core_and_service_forbid_unsafe() -> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let roots = [
        root.join("crates/cu-core/src/lib.rs"),
        root.join("crates/cu-service/src/lib.rs"),
        root.join("crates/cu-service/src/main.rs"),
    ];
    for path in roots {
        let text = std::fs::read_to_string(&path)?;
        assert!(
            text.contains("#![forbid(unsafe_code)]"),
            "{} must forbid unsafe code",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn uds30_no_mach_service() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the first-party production source tree and the built binary.
    let sources = production_sources()?;

    // Act and assert: no XPC module, NSXPC registration or Mach service symbol.
    assert!(!sources.is_empty(), "production sources were discovered");
    assert_source_paths_avoid_component("xpc")?;
    assert_tokens_absent_from_sources(NSXPC_FORBIDDEN_TOKENS)?;
    assert_tokens_absent_from_binary(NSXPC_FORBIDDEN_TOKENS)?;
    assert_manifests_avoid("xpc")?;
    assert_core_and_service_forbid_unsafe()?;
    Ok(())
}

#[test]
fn uds31_no_service_telemetry_egress() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the first-party production source tree.
    let sources = production_sources()?;

    // Act and assert: no telemetry module, hook or event name is present.
    assert!(!sources.is_empty(), "production sources were discovered");
    assert_source_paths_avoid_component("telemetry")?;
    assert_tokens_absent_from_sources(TELEMETRY_FORBIDDEN_TOKENS)?;
    assert_tokens_absent_from_binary(TELEMETRY_FORBIDDEN_TOKENS)?;
    assert_manifests_avoid("telemetry")?;
    Ok(())
}

const TOKEN_PROVENANCE_FIXTURE: &str = "fixtures/kimicu-0.7.10/uds/runtime-token-provenance.json";
const VERBATIM_TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";

fn token_provenance_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = repo_root().join(TOKEN_PROVENANCE_FIXTURE);
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn write_verbatim_token(
    paths: &cu_core::paths::InstallPaths,
) -> Result<(), Box<dyn std::error::Error>> {
    paths.ensure_root()?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(paths.runtime_token())?;
    file.write_all(VERBATIM_TOKEN_TEXT.as_bytes())?;
    file.flush()?;
    Ok(())
}

fn assert_fixture_token_provenance(
    fixture: &Value,
    paths: &cu_core::paths::InstallPaths,
) -> Result<(), Box<dyn std::error::Error>> {
    let observed = &fixture["observed"];
    let length = usize::try_from(
        observed["length"]
            .as_u64()
            .ok_or_else(|| io::Error::other("observed.length"))?,
    )?;
    let raw = std::fs::read(paths.runtime_token())?;
    let mode = std::fs::metadata(paths.runtime_token())?
        .permissions()
        .mode()
        & 0o777;
    let loaded = cu_core::uds::token::load(&paths.runtime_token())?;
    let read = paths.read_token()?;
    assert_eq!(
        observed["token_file"],
        json!("~/Library/Application Support/KimiCU/runtime.token")
    );
    assert_eq!(observed["length"], json!(36));
    assert_eq!(observed["shape"], json!("UUID (8-4-4-4-12)"));
    assert_eq!(observed["mode"], json!("0o600"));
    assert_eq!(
        fixture["result"],
        json!(
            "hello succeeded when the client sent the file contents verbatim as the `token` field; no derivation was needed."
        )
    );
    assert_eq!(
        fixture["asserts"],
        json!("token file contents used verbatim authenticate a same-user client")
    );
    assert_eq!(raw.len(), length);
    assert_eq!(length, 36);
    assert_eq!(mode, 0o600);
    assert_eq!(raw, VERBATIM_TOKEN_TEXT.as_bytes());
    assert_eq!(loaded.as_bytes().as_slice(), raw.as_slice());
    assert_eq!(read.as_bytes().as_slice(), raw.as_slice());
    assert_eq!(loaded, read);
    Ok(())
}

fn stream_closed(stream: &mut UnixStream) -> Result<bool, Box<dyn std::error::Error>> {
    let mut byte = [0_u8; 1];
    Ok(stream.read(&mut byte)? == 0)
}

fn assert_service_verbatim_token(service: &Service) -> Result<(), Box<dyn std::error::Error>> {
    let token_path = service.root.path().join("runtime.token");
    let raw = std::fs::read(&token_path)?;
    let mode = std::fs::metadata(&token_path)?.permissions().mode() & 0o777;
    let verbatim = service.token()?;
    let mut accepted = service.connect()?;
    let hello = send_message(&mut accepted, &hello_request(&verbatim))?;
    let derived: String = verbatim.chars().rev().collect();
    let mut refused = service.connect()?;
    let refusal = send_message(&mut refused, &hello_request(&derived))?;
    let closed = stream_closed(&mut refused)?;
    assert_eq!(raw.len(), 36);
    assert_eq!(mode, 0o600);
    assert_eq!(raw, verbatim.as_bytes());
    assert_ne!(derived, verbatim);
    assert_eq!(hello["ok"], json!(true));
    assert_eq!(hello["protocol"], json!(PROTOCOL));
    assert_eq!(refusal["ok"], json!(false));
    assert_eq!(refusal["error_code"], json!("unauthorized"));
    assert_eq!(
        refusal["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(
        closed,
        "a derived token is refused and closes the connection"
    );
    Ok(())
}

#[test]
fn uds11_token_provenance() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the U-04 fixture, a 0600 token file and a real same-user service.
    let fixture = token_provenance_fixture()?;
    let directory = tempfile::TempDir::new()?;
    let paths = cu_core::paths::InstallPaths::new(directory.path());
    write_verbatim_token(&paths)?;
    let service = Service::start()?;

    // Act
    assert_fixture_token_provenance(&fixture, &paths)?;
    assert_service_verbatim_token(&service)?;

    // Assert
    assert_eq!(fixture["observed"]["length"], json!(36));
    Ok(())
}

fn watch_clock_sequence(values: Vec<u64>) -> MockClock {
    let calls = values.len();
    let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(
        values.into_iter().map(Duration::from_millis).collect(),
    ));
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || {
        let mut guard = match ticks.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.pop_front().unwrap_or(Duration::MAX)
    });
    clock
}

fn assert_watchdog_constants() {
    assert_eq!(WATCHDOG_INTERVAL, Duration::from_secs(15));
    assert_eq!(WATCHDOG_INTERVAL.as_millis(), 15_000);
    assert_eq!(REBIND_BASE_DELAY, Duration::from_millis(500));
    assert_eq!(REBIND_MAX_DELAY, Duration::from_secs(30));
    assert_eq!(REBIND_REASON_LISTEN_FD_INVALID, "listen-fd-invalid");
    assert_eq!(
        REBIND_REASON_PATH_MISSING_OR_REPLACED,
        "path-missing-or-replaced"
    );
    assert_eq!(WatchdogStatus::Stopped.as_str(), "stopped");
    assert_eq!(WatchdogStatus::Rebinding.as_str(), "rebinding");
    assert_eq!(WatchdogStatus::Listening.as_str(), "listening");
    assert_eq!(RebindReason::ListenFdInvalid.as_str(), "listen-fd-invalid");
    assert_eq!(
        RebindReason::PathMissingOrReplaced.as_str(),
        "path-missing-or-replaced"
    );
}

fn assert_watchdog_backoff() {
    let table = [
        (0_u32, Duration::from_millis(500)),
        (1, Duration::from_secs(1)),
        (2, Duration::from_secs(2)),
        (5, Duration::from_secs(16)),
        (6, Duration::from_secs(30)),
        (7, Duration::from_secs(30)),
        (64, Duration::from_secs(30)),
        (u32::MAX, Duration::from_secs(30)),
    ];
    for (retry, expected) in table {
        assert_eq!(rebind_delay(retry), expected, "retry {retry}");
    }
}

fn assert_watchdog_real_probe(socket: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let listener = UnixListener::bind(socket)?;
    let metadata = std::fs::metadata(socket)?;
    let identity = socket_identity(socket)?;
    let invalid = probe_with(|| false, socket, identity);
    let healthy = probe_listener(&listener, socket, identity);
    let missing_path = socket.with_file_name("missing.sock");
    let missing_probe = probe_with(|| true, &missing_path, identity);
    std::fs::remove_file(socket)?;
    let missing = probe_listener(&listener, socket, identity);
    let replacement = UnixListener::bind(socket)?;
    let replacement_identity = socket_identity(socket)?;
    let replaced_identity = SocketIdentity {
        dev: replacement_identity.dev,
        ino: replacement_identity.ino.wrapping_add(1),
    };
    let replaced = probe_listener(&listener, socket, replaced_identity);
    let rebound = probe_listener(&replacement, socket, replacement_identity);
    assert_eq!(
        identity,
        SocketIdentity {
            dev: metadata.dev(),
            ino: metadata.ino(),
        }
    );
    assert_eq!(invalid, ListenerHealth::ListenFdInvalid);
    assert_eq!(healthy, ListenerHealth::Healthy);
    assert_eq!(missing_probe, ListenerHealth::PathMissingOrReplaced);
    assert_eq!(missing, ListenerHealth::PathMissingOrReplaced);
    assert_eq!(replaced, ListenerHealth::PathMissingOrReplaced);
    assert_eq!(rebound, ListenerHealth::Healthy);
    Ok(())
}

fn assert_watchdog_lifecycle() {
    let clock = watch_clock_sequence(vec![0, 14_999, 15_000, 30_000, 30_500, 31_500, 46_500]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.status(), WatchdogStatus::Stopped);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(15_000));
    assert_eq!(watchdog.tick(|| ListenerHealth::Healthy), TickOutcome::Idle);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(
        watchdog.tick(|| ListenerHealth::Healthy),
        TickOutcome::Listening
    );
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(30_000));
    assert_eq!(
        watchdog.tick(|| ListenerHealth::PathMissingOrReplaced),
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(
        watchdog.last_reason(),
        Some(RebindReason::PathMissingOrReplaced)
    );
    assert_eq!(watchdog.retry(), 1);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(30_500));
    assert_eq!(
        watchdog.tick(|| ListenerHealth::PathMissingOrReplaced),
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(1_000),
        }
    );
    assert_eq!(watchdog.retry(), 2);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(31_500));
    assert_eq!(
        watchdog.tick(|| ListenerHealth::Healthy),
        TickOutcome::Listening
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(46_500));
    assert_eq!(
        watchdog.tick(|| ListenerHealth::ListenFdInvalid),
        TickOutcome::Rebind {
            reason: RebindReason::ListenFdInvalid,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(watchdog.last_reason(), Some(RebindReason::ListenFdInvalid));
    assert_eq!(watchdog.stop(), WatchdogStatus::Stopped);
}

fn assert_watchdog_invalid_fd_reason() {
    let clock = watch_clock_sequence(vec![0, 15_000]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);
    assert_eq!(
        watchdog.tick(|| ListenerHealth::ListenFdInvalid),
        TickOutcome::Rebind {
            reason: RebindReason::ListenFdInvalid,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.last_reason(), Some(RebindReason::ListenFdInvalid));
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
}

fn assert_watchdog_stopped_lifecycle() {
    let clock = watch_clock_sequence(vec![0]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.status(), WatchdogStatus::Stopped);
    assert_eq!(watchdog.tick(|| ListenerHealth::Healthy), TickOutcome::Idle);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);
    assert_eq!(watchdog.stop(), WatchdogStatus::Stopped);
    assert_eq!(watchdog.tick(|| ListenerHealth::Healthy), TickOutcome::Idle);
    assert_eq!(watchdog.status(), WatchdogStatus::Stopped);
}

fn assert_status_handler_vocabulary() {
    let store = PreviewStore::new();
    let cases = [
        (Some(WatchdogStatus::Listening), "listening"),
        (Some(WatchdogStatus::Rebinding), "rebinding"),
        (Some(WatchdogStatus::Stopped), "stopped"),
        (None, "disabled"),
    ];
    for (watchdog_status, expected) in cases {
        let context = AdminContext {
            runtime_version: "uds27-runtime",
            permissions: None,
            permission_runtime: None,
            preview: &store,
            watchdog_status,
            state_root: None,
            safari: None,
            recording: None,
            update: None,
        };
        assert_eq!(
            status_get(&context, &Map::new()).expect("status get")["status"],
            json!(expected)
        );
    }
    assert_eq!(RuntimeStatus::Listening.as_str(), "listening");
    assert_eq!(RuntimeStatus::Stopped.as_str(), "stopped");
    assert_eq!(RuntimeStatus::Rebinding.as_str(), "rebinding");
    assert_eq!(RuntimeStatus::Disabled.as_str(), "disabled");
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Listening)),
        RuntimeStatus::Listening
    );
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Stopped)),
        RuntimeStatus::Stopped
    );
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Rebinding)),
        RuntimeStatus::Rebinding
    );
    assert_eq!(RuntimeStatus::from_watchdog(None), RuntimeStatus::Disabled);
    let shared = SharedWatchdogStatus::new(WatchdogStatus::Rebinding);
    assert_eq!(shared.get(), WatchdogStatus::Rebinding);
}

#[test]
fn uds27_watchdog_rebind_status() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real socket path and the injected monotonic clock.
    let directory = tempfile::TempDir::new()?;
    let socket = directory.path().join("runtime.sock");

    // Act
    assert_watchdog_constants();
    assert_watchdog_backoff();
    assert_watchdog_real_probe(&socket)?;
    assert_watchdog_lifecycle();
    assert_watchdog_invalid_fd_reason();
    assert_watchdog_stopped_lifecycle();
    assert_status_handler_vocabulary();

    // Assert
    assert_eq!(WATCHDOG_INTERVAL, Duration::from_secs(15));
    Ok(())
}
