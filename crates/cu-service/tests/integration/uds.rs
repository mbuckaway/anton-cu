// SPDX-License-Identifier: LicenseRef-Proprietary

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

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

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
    ADMIN_OPS, ADMIN_VERSION, AdminContext, AdminOp, ERROR_UNSUPPORTED_OP, FROZEN_ADMIN_OPS,
    LATER_ADMIN_OPS, PreviewStore, REASON_NOT_IMPLEMENTED, SubsystemState, route_op,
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

fn send_message(
    stream: &mut UnixStream,
    value: &Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    send_value(stream, value)?;
    read_value(stream)
}

fn hello_request(token: &str) -> Value {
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
        preview,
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
        assert_eq!(route_op(op, &empty, &context)?, unlanded_admin_value(op));
    }
    assert_eq!(
        route_op("bogus.admin.op", &empty, &context),
        Err(ProtocolError::invalid_request(ERROR_UNSUPPORTED_OP))
    );
    assert_eq!(ADMIN_VERSION, 1);
    assert_eq!(ADMIN_OPS.len(), 11);
    assert_eq!(FROZEN_ADMIN_OPS.len(), 17);
    assert_eq!(AdminOp::parse("status.get"), Some(AdminOp::StatusGet));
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
