// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the three system-state subscription tools over UDS.

use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::uds::cancel::{CancelOutcome, cancel};
use cu_core::uds::conn::Connection;
use cu_core::uds::deadline::{
    Deadline, DeadlineOutcome, ERROR_CODE_DEADLINE_EXCEEDED, ERROR_DEADLINE_EXCEEDED,
    ERROR_DEADLINE_EXCEEDED_LEN, complete,
};
use cu_core::uds::diagnostics::{
    Diagnostics, REASON_CANCELLED, REASON_DEADLINE_EXCEEDED, REASON_DISCONNECTED, record,
    record_with,
};
use cu_core::uds::invoke::{Session, admit};
use cu_core::uds::json::RpcId;
use cu_core::uds::pending::Pending;
use cu_macos::codesign::{
    APP_BUNDLE_ID, APP_TEAM_ID, AuditToken, LOCAL_PEERTOKEN, PeerIdentity, PeerPolicy, PeerProbe,
    PeerRejection, PeerTier, PeerVerdict, SOL_LOCAL, accepts_with, audit_token,
    audit_token_from_result,
};
use serde_json::{Map, Value, json};

use crate::support::{PROTOCOL, Service, hello_request, is_closed, merged, read_value, send_value};

fn fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/tools/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn error_text(fixture: &Value, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let entries = fixture["observed"]["error_strings"]
        .as_array()
        .ok_or_else(|| io::Error::other("error_strings"))?;
    let entry = entries
        .iter()
        .find(|entry| entry["name"].as_str() == Some(name))
        .ok_or_else(|| io::Error::other(format!("missing error string {name}")))?;
    let text = entry["text"]
        .as_str()
        .ok_or_else(|| io::Error::other(format!("missing text for {name}")))?;
    Ok(text.to_owned())
}

fn assert_error_strings_fixture_backed(fixture: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let entries = fixture["observed"]["error_strings"]
        .as_array()
        .ok_or_else(|| io::Error::other("error_strings"))?;
    let checked: Vec<(String, usize)> = entries
        .iter()
        .map(
            |entry| -> Result<(String, usize), Box<dyn std::error::Error>> {
                let text = entry["text"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("error text"))?;
                let byte_length = entry["byte_length"]
                    .as_u64()
                    .ok_or_else(|| io::Error::other("byte_length"))?;
                Ok((text.to_owned(), usize::try_from(byte_length)?))
            },
        )
        .collect::<Result<_, _>>()?;
    assert!(!checked.is_empty(), "the fixture carries error strings");
    for (text, byte_length) in &checked {
        assert_eq!(text.len(), *byte_length, "error string length for {text:?}");
    }
    Ok(())
}

fn keys(value: &Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let object = value
        .as_object()
        .ok_or_else(|| io::Error::other("expected a JSON object"))?;
    let mut names: Vec<String> = object.keys().cloned().collect();
    names.sort();
    Ok(names)
}

fn fixture_names(fixture: &Value, key: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let items = fixture["observed"][key]
        .as_array()
        .ok_or_else(|| io::Error::other(format!("observed.{key}")))?;
    items
        .iter()
        .map(|item| -> Result<String, Box<dyn std::error::Error>> {
            let text = item
                .as_str()
                .ok_or_else(|| io::Error::other(format!("observed.{key} item")))?;
            Ok(text.to_owned())
        })
        .collect()
}

fn assert_keys_within_fixture(
    value: &Value,
    fixture: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let allowed = fixture_names(fixture, "result_keys")?;
    for key in keys(value)? {
        assert!(
            allowed.contains(&key),
            "unexpected result key {key:?} outside fixture set {allowed:?}"
        );
    }
    Ok(())
}

fn hello(
    service: &Service,
    observation_context: Option<&str>,
) -> Result<(UnixStream, String, String), Box<dyn std::error::Error>> {
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = match observation_context {
        Some(context) => merged(
            hello_request("hello-system-state", &token),
            json!({"observation_context": context}),
        ),
        None => hello_request("hello-system-state", &token),
    };
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let context = reply["observation_context"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no observation_context"))?
        .to_owned();
    Ok((stream, session_id, context))
}

fn invoke(
    stream: &mut UnixStream,
    session_id: &str,
    approval: &str,
    id: &str,
    request_id: &str,
    method: &str,
    arguments: Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    send_value(
        stream,
        &json!({
            "type": "invoke",
            "id": id,
            "request_id": request_id,
            "session_id": session_id,
            "method": method,
            "approval_token": approval,
            "arguments": arguments,
            "deadline_ms": 5000,
        }),
    )?;
    read_value(stream)
}

fn value_of(reply: &Value) -> Result<&Value, Box<dyn std::error::Error>> {
    let value = reply
        .get("value")
        .ok_or_else(|| io::Error::other("reply has no value object"))?;
    Ok(value)
}

#[test]
fn uds34_subscribe_system_state() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let subscribe_fixture = fixture("subscribe-system-state.json")?;
    assert_error_strings_fixture_backed(&subscribe_fixture)?;
    let invalid_arguments_message = error_text(
        &subscribe_fixture,
        "invalid_system_state_subscription_arguments",
    )?;
    let invalid_arguments_code = error_text(&subscribe_fixture, "invalid_arguments")?;
    let target_not_found_message = error_text(
        &subscribe_fixture,
        "no_target_app_for_system_state_subscription",
    )?;
    let target_not_found_code = error_text(&subscribe_fixture, "target_not_found")?;
    let notifications = &subscribe_fixture["observed"]["notifications"];
    assert_eq!(notifications["contains_history_array"], json!(false));
    assert_eq!(
        notifications["contains_screen_contents_field"],
        json!(false)
    );
    assert_eq!(notifications["contains_text_value_field"], json!(false));
    assert_eq!(
        notifications["latest_reason_is_single_optional"],
        json!(true)
    );
    let state_keys = fixture_names(&subscribe_fixture, "state_snapshot_keys")?;
    let frontmost_keys = fixture_names(&subscribe_fixture, "frontmost_keys")?;
    let focus_keys = fixture_names(&subscribe_fixture, "focus_keys")?;
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, _context) = hello(&service, None)?;

    // Act
    let first = invoke(
        &mut stream,
        &session_id,
        &approval,
        "sub-1",
        "req-sub-1",
        "subscribe_system_state",
        json!({}),
    )?;
    let repeat = invoke(
        &mut stream,
        &session_id,
        &approval,
        "sub-2",
        "req-sub-2",
        "subscribe_system_state",
        json!({}),
    )?;
    let invalid = invoke(
        &mut stream,
        &session_id,
        &approval,
        "sub-3",
        "req-sub-3",
        "subscribe_system_state",
        json!({"pid": "not-an-integer"}),
    )?;
    let missing_target = invoke(
        &mut stream,
        &session_id,
        &approval,
        "sub-4",
        "req-sub-4",
        "subscribe_system_state",
        json!({"app": "com.example.antons-cu-no-such-running-app"}),
    )?;

    // Assert
    let first_value = value_of(&first)?;
    assert_keys_within_fixture(first_value, &subscribe_fixture)?;
    assert_eq!(keys(first_value)?, vec!["ok", "state", "subscription_id"]);
    assert_eq!(first_value["ok"], json!(true));
    let subscription_id = first_value["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing subscription_id"))?;
    assert!(cu_core::uds::is_uuid(subscription_id));
    let state = &first_value["state"];
    assert_eq!(keys(state)?, state_keys);
    assert_eq!(keys(&state["frontmost"])?, frontmost_keys);
    assert_eq!(keys(&state["focus"])?, focus_keys);
    assert_eq!(state.get("history"), None);
    assert_eq!(state.get("screen_contents"), None);
    assert_eq!(state.get("text"), None);
    assert_eq!(state.get("tree_text"), None);

    let repeat_value = value_of(&repeat)?;
    assert_eq!(repeat_value["ok"], json!(true));
    assert_eq!(repeat_value["subscription_id"], json!(subscription_id));
    assert_eq!(
        repeat_value["subscription_id"].as_str(),
        first_value["subscription_id"].as_str(),
        "a repeat subscribe reuses the same subscription_id"
    );
    assert_eq!(&repeat_value["state"], &first_value["state"]);

    let invalid_value = value_of(&invalid)?;
    assert_keys_within_fixture(invalid_value, &subscribe_fixture)?;
    assert_eq!(keys(invalid_value)?, vec!["error", "error_code", "ok"]);
    assert_eq!(invalid_value["ok"], json!(false));
    assert_eq!(invalid_value["error"], json!(invalid_arguments_message));
    assert_eq!(invalid_value["error_code"], json!(invalid_arguments_code));
    assert_eq!(invalid_arguments_message.len(), 43);
    assert_eq!(invalid_arguments_code, "invalid_arguments");

    let missing_value = value_of(&missing_target)?;
    assert_eq!(missing_value["ok"], json!(false), "{missing_value}");
    assert_eq!(missing_value["error"], json!(target_not_found_message));
    assert_eq!(missing_value["error_code"], json!(target_not_found_code));
    assert_eq!(target_not_found_message.len(), 43);
    assert_eq!(target_not_found_code, "target_not_found");
    Ok(())
}

#[test]
fn uds35_get_system_state() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let get_fixture = fixture("get-system-state.json")?;
    assert_error_strings_fixture_backed(&get_fixture)?;
    let requires_message = error_text(
        &get_fixture,
        "get_system_state_requires_a_valid_subscription_id",
    )?;
    let not_found_message = error_text(
        &get_fixture,
        "system_state_subscription_was_not_found_for_this_client",
    )?;
    let not_found_code = error_text(&get_fixture, "subscription_not_found")?;
    let invalid_code = error_text(&get_fixture, "invalid_arguments")?;
    let state_keys = fixture_names(&get_fixture, "state_snapshot_keys")?;
    assert_eq!(
        get_fixture["observed"]["subscription_center"]["args_field"],
        json!("subscription_id")
    );
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, context) = hello(&service, None)?;
    let subscribed = invoke(
        &mut stream,
        &session_id,
        &approval,
        "get-sub",
        "req-get-sub",
        "subscribe_system_state",
        json!({}),
    )?;
    let subscription_id = value_of(&subscribed)?["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing subscription_id"))?
        .to_owned();
    let (mut other_stream, other_session, _) = hello(&service, Some(&context))?;

    // Act
    let latest = invoke(
        &mut stream,
        &session_id,
        &approval,
        "get-1",
        "req-get-1",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let foreign_connection = invoke(
        &mut other_stream,
        &other_session,
        &approval,
        "get-2",
        "req-get-2",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let unknown_uuid = invoke(
        &mut stream,
        &session_id,
        &approval,
        "get-3",
        "req-get-3",
        "get_system_state",
        json!({"subscription_id": "00000000-0000-4000-8000-000000000000"}),
    )?;
    let missing_arg = invoke(
        &mut stream,
        &session_id,
        &approval,
        "get-4",
        "req-get-4",
        "get_system_state",
        json!({}),
    )?;
    let still_owned = invoke(
        &mut stream,
        &session_id,
        &approval,
        "get-5",
        "req-get-5",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;

    // Assert
    let latest_value = value_of(&latest)?;
    assert_keys_within_fixture(latest_value, &get_fixture)?;
    assert_eq!(keys(latest_value)?, vec!["ok", "state", "subscription_id"]);
    assert_eq!(latest_value["ok"], json!(true));
    assert_eq!(latest_value["subscription_id"], json!(subscription_id));
    assert_eq!(keys(&latest_value["state"])?, state_keys);
    assert_eq!(latest_value["state"].get("history"), None);
    assert_eq!(latest_value["state"].get("text"), None);
    assert_eq!(latest_value["state"].get("screen_contents"), None);

    let foreign_value = value_of(&foreign_connection)?;
    assert_keys_within_fixture(foreign_value, &get_fixture)?;
    assert_eq!(keys(foreign_value)?, vec!["error", "error_code", "ok"]);
    assert_eq!(foreign_value["ok"], json!(false));
    assert_eq!(foreign_value["error"], json!(not_found_message));
    assert_eq!(foreign_value["error_code"], json!(not_found_code));
    assert_eq!(not_found_message.len(), 55);
    assert_eq!(not_found_code, "subscription_not_found");

    let unknown_value = value_of(&unknown_uuid)?;
    assert_eq!(unknown_value["ok"], json!(false));
    assert_eq!(unknown_value["error"], json!(not_found_message));
    assert_eq!(unknown_value["error_code"], json!(not_found_code));

    let missing_value = value_of(&missing_arg)?;
    assert_eq!(missing_value["ok"], json!(false));
    assert_eq!(missing_value["error"], json!(requires_message));
    assert_eq!(missing_value["error_code"], json!(invalid_code));
    assert_eq!(requires_message.len(), 49);
    assert_eq!(invalid_code, "invalid_arguments");

    let still_value = value_of(&still_owned)?;
    assert_eq!(still_value["ok"], json!(true));
    assert_eq!(still_value["subscription_id"], json!(subscription_id));
    assert_eq!(&still_value["state"], &latest_value["state"]);
    Ok(())
}

#[test]
fn uds36_unsubscribe_system_state() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let unsubscribe_fixture = fixture("unsubscribe-system-state.json")?;
    assert_error_strings_fixture_backed(&unsubscribe_fixture)?;
    let requires_message = error_text(
        &unsubscribe_fixture,
        "unsubscribe_system_state_requires_a_valid_subscription_id",
    )?;
    let not_found_message = error_text(
        &unsubscribe_fixture,
        "system_state_subscription_was_not_found_for_this_client",
    )?;
    let not_found_code = error_text(&unsubscribe_fixture, "subscription_not_found")?;
    let invalid_code = error_text(&unsubscribe_fixture, "invalid_arguments")?;
    let teardown = unsubscribe_fixture["observed"]["subscription_center"]["teardown_semantics"]
        .as_str()
        .ok_or_else(|| io::Error::other("teardown_semantics"))?;
    assert!(teardown.contains("removeLocked"));
    assert!(teardown.contains("invalidate"));
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, context) = hello(&service, None)?;
    let subscribed = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-sub",
        "req-unsub-sub",
        "subscribe_system_state",
        json!({}),
    )?;
    let subscription_id = value_of(&subscribed)?["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing subscription_id"))?
        .to_owned();
    let (mut other_stream, other_session, _) = hello(&service, Some(&context))?;

    // Act
    let stop = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-1",
        "req-unsub-1",
        "unsubscribe_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let get_after = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-2",
        "req-unsub-2",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let foreign = invoke(
        &mut other_stream,
        &other_session,
        &approval,
        "unsub-3",
        "req-unsub-3",
        "unsubscribe_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let missing = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-4",
        "req-unsub-4",
        "unsubscribe_system_state",
        json!({}),
    )?;

    let second_sub = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-sub-2",
        "req-unsub-sub-2",
        "subscribe_system_state",
        json!({}),
    )?;
    let second_id = value_of(&second_sub)?["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing second subscription_id"))?
        .to_owned();
    let foreign_stop = invoke(
        &mut other_stream,
        &other_session,
        &approval,
        "unsub-5",
        "req-unsub-5",
        "unsubscribe_system_state",
        json!({"subscription_id": second_id}),
    )?;
    let still_owned = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-6",
        "req-unsub-6",
        "get_system_state",
        json!({"subscription_id": second_id}),
    )?;
    let owned_stop = invoke(
        &mut stream,
        &session_id,
        &approval,
        "unsub-7",
        "req-unsub-7",
        "unsubscribe_system_state",
        json!({"subscription_id": second_id}),
    )?;

    // Assert
    let stop_value = value_of(&stop)?;
    assert_keys_within_fixture(stop_value, &unsubscribe_fixture)?;
    assert_eq!(keys(stop_value)?, vec!["ok", "subscription_id"]);
    assert_eq!(stop_value["ok"], json!(true));
    assert_eq!(stop_value["subscription_id"], json!(subscription_id));

    let get_after_value = value_of(&get_after)?;
    assert_eq!(get_after_value["ok"], json!(false));
    assert_eq!(get_after_value["error"], json!(not_found_message));
    assert_eq!(get_after_value["error_code"], json!(not_found_code));

    let foreign_value = value_of(&foreign)?;
    assert_eq!(foreign_value["ok"], json!(false));
    assert_eq!(foreign_value["error"], json!(not_found_message));
    assert_eq!(foreign_value["error_code"], json!(not_found_code));

    let missing_value = value_of(&missing)?;
    assert_keys_within_fixture(missing_value, &unsubscribe_fixture)?;
    assert_eq!(keys(missing_value)?, vec!["error", "error_code", "ok"]);
    assert_eq!(missing_value["ok"], json!(false));
    assert_eq!(missing_value["error"], json!(requires_message));
    assert_eq!(missing_value["error_code"], json!(invalid_code));
    assert_eq!(requires_message.len(), 57);

    let foreign_stop_value = value_of(&foreign_stop)?;
    assert_eq!(foreign_stop_value["ok"], json!(false));
    assert_eq!(foreign_stop_value["error"], json!(not_found_message));
    assert_eq!(foreign_stop_value["error_code"], json!(not_found_code));

    let still_value = value_of(&still_owned)?;
    assert_eq!(still_value["ok"], json!(true));
    assert_eq!(still_value["subscription_id"], json!(second_id));

    let owned_stop_value = value_of(&owned_stop)?;
    assert_eq!(owned_stop_value["ok"], json!(true));
    assert_eq!(owned_stop_value["subscription_id"], json!(second_id));
    Ok(())
}

fn peer_policy_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/uds/peer-policy-seccode-errors.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn peer_verdict(
    identity: Option<PeerIdentity>,
    token: Option<AuditToken>,
    allow_unsigned: bool,
) -> PeerVerdict {
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = move |_fd| token;
    let identity = move |_token: &AuditToken| identity.clone();
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned,
    };
    accepts_with(3, &PeerPolicy::app_identity(), &probe)
}

#[test]
fn uds21_peer_signature_gate() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the target policy through injected facts (no TCC).
    let app = PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some(APP_BUNDLE_ID.to_owned()),
        None,
    );
    let team_only = PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some("ca.buckaway.anton-cu.harness".to_owned()),
        None,
    );
    let outside = PeerIdentity::new(
        Some("OTHERTEAM1".to_owned()),
        Some("com.example.agent".to_owned()),
        None,
    );
    let token = Some([3_u8; 32]);

    // Act: policy verdicts.
    let signed_app = peer_verdict(Some(app), token, false);
    let signed_agent = peer_verdict(Some(team_only), token, false);
    let unsigned_rejected = peer_verdict(None, None, false);
    let outside_policy = peer_verdict(Some(outside), token, true);
    let dev_override = peer_verdict(None, None, true);

    // Assert: policy verdicts.
    assert_eq!(signed_app, PeerVerdict::Accepted(PeerTier::Admin));
    assert_eq!(signed_agent, PeerVerdict::Rejected(PeerRejection::Identity));
    assert_eq!(
        unsigned_rejected,
        PeerVerdict::Rejected(PeerRejection::Identity)
    );
    assert_eq!(
        outside_policy,
        PeerVerdict::Rejected(PeerRejection::Identity)
    );
    assert_eq!(dev_override, PeerVerdict::Accepted(PeerTier::Tool));

    // Act: a real service with the override off closes an unsigned peer with no reply.
    let mut rejecting = Service::start_rejecting_unsigned()?;
    let rejecting_token = rejecting.token()?;
    let mut rejected_stream = rejecting.connect()?;
    send_value(
        &mut rejected_stream,
        &hello_request("unsigned", &rejecting_token),
    )?;
    let mut buffer = [0_u8; 1];
    let read = rejected_stream.read(&mut buffer)?;
    let log_line = rejecting.read_stderr_line()?;

    // Assert: closed with no reply and logged.
    assert_eq!(read, 0);
    assert_eq!(log_line, "anton-cu runtime: rejected peer identity\n");

    // Act: the dev spawn harness admits its unsigned client with the override.
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    send_value(&mut stream, &hello_request("override", &token))?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn uds22_peer_audit_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut short_buffer = [9_u8; 32];
    let mut failed_buffer = [9_u8; 32];
    let mut exact_buffer = [9_u8; 32];
    let mut long_buffer = [9_u8; 32];
    let (client, _server) = UnixStream::pair()?;

    // Act
    let short = audit_token_from_result(0, 31, &mut short_buffer);
    let failed = audit_token_from_result(1, 32, &mut failed_buffer);
    let exact = audit_token_from_result(0, 32, &mut exact_buffer);
    let long = audit_token_from_result(0, 64, &mut long_buffer);
    let real = audit_token(client.as_raw_fd());

    // Assert
    assert_eq!(SOL_LOCAL, 0);
    assert_eq!(LOCAL_PEERTOKEN, 6);
    assert_eq!(short, None);
    assert_eq!(short_buffer, [0_u8; 32]);
    assert_eq!(failed, None);
    assert_eq!(failed_buffer, [0_u8; 32]);
    assert_eq!(exact, Some([9_u8; 32]));
    assert_eq!(long, Some([9_u8; 32]));
    assert_eq!(real.map(|value| value.len()), Some(32));
    Ok(())
}

#[test]
fn uds23_peer_seccode_mapping() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the fixture records the 0.7.10 facts and the unrecovered OSStatus mapping.
    let fixture = peer_policy_fixture()?;
    let observed = &fixture["observed"];
    let static_facts = &fixture["static"];
    let app = PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some(APP_BUNDLE_ID.to_owned()),
        None,
    );
    let team_only = PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some("ca.buckaway.anton-cu.harness".to_owned()),
        None,
    );
    let outside = PeerIdentity::new(
        Some("OTHERTEAM1".to_owned()),
        Some("com.example.agent".to_owned()),
        None,
    );
    let token = Some([5_u8; 32]);

    // Act: the target typed mapping (D-13/RD-2) over identity outcomes.
    let app_tier = cu_macos::codesign::evaluate(&app, &PeerPolicy::app_identity());
    let team_tier = cu_macos::codesign::evaluate(&team_only, &PeerPolicy::app_identity());
    let outside_tier = cu_macos::codesign::evaluate(&outside, &PeerPolicy::app_identity());
    let unsigned = peer_verdict(None, None, false);
    let override_admit = peer_verdict(None, None, true);
    let signed_admit = peer_verdict(Some(app), token, false);

    // Assert: fixture facts, no invented OSStatus values.
    assert_eq!(observed["client"], json!("unsigned same-user python3"));
    assert_eq!(observed["hello_ok"], json!(true));
    assert_eq!(observed["requires_approval_token"], json!(false));
    assert_eq!(
        static_facts["gate"],
        json!("token file + same-user euid check by default; no SecCode requirement observed")
    );
    assert_eq!(
        static_facts["osstatus_mapping"],
        json!("unrecovered (U-08)")
    );
    assert_eq!(
        static_facts["note_reference"],
        json!("docs/re/notes/peer-policy-audit.md")
    );
    assert_eq!(
        fixture["asserts"],
        json!("an unsigned same-user peer is admitted on the default 0.7.10 build")
    );

    // Assert: target mapping rejects on any missing or mismatched identity.
    assert_eq!(app_tier, Some(PeerTier::Admin));
    assert_eq!(team_tier, None);
    assert_eq!(outside_tier, None);
    assert_eq!(unsigned, PeerVerdict::Rejected(PeerRejection::Identity));
    assert_eq!(override_admit, PeerVerdict::Accepted(PeerTier::Tool));
    assert_eq!(signed_admit, PeerVerdict::Accepted(PeerTier::Admin));
    Ok(())
}

fn send_raw(stream: &mut UnixStream, body: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let frame = cu_core::uds::frame::FrameCodec::encode(body)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

fn raw_close(service: &Service, body: &[u8]) -> Result<bool, Box<dyn std::error::Error>> {
    let mut stream = service.connect()?;
    send_raw(&mut stream, body)?;
    Ok(is_closed(&mut stream))
}

fn wire_failure(
    service: &Service,
    value: &Value,
) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let mut stream = service.connect()?;
    send_value(&mut stream, value)?;
    let reply = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);
    Ok((reply, closed))
}

fn send_message(
    stream: &mut UnixStream,
    value: &Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    send_value(stream, value)?;
    read_value(stream)
}

fn without(mut value: Value, key: &str) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.remove(key);
    }
    value
}

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn without_object(value: Value, key: &str) -> Map<String, Value> {
    object_of(without(value, key))
}

fn hello_without_id(token: &str) -> Value {
    json!({
        "type": "hello",
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
    })
}

fn invoke_message(session_id: &str, approval: &str, extra: Value) -> Value {
    merged(
        json!({
            "type": "invoke",
            "id": "gate",
            "request_id": "req-gate",
            "session_id": session_id,
            "method": "subscribe_system_state",
            "approval_token": approval,
            "arguments": {},
            "deadline_ms": 5000,
        }),
        extra,
    )
}

fn authenticated_stream(
    service: &Service,
    id: &str,
) -> Result<(UnixStream, String), Box<dyn std::error::Error>> {
    let token = service.token()?;
    let mut stream = service.connect()?;
    send_value(&mut stream, &hello_request(id, &token))?;
    let reply = read_value(&mut stream)?;
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    Ok((stream, session_id))
}

#[test]
fn uds08_envelope_and_message_types() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the four source types and the additive admin type.
    assert_eq!(
        cu_core::uds::dispatch::SOURCE_MESSAGE_TYPES,
        ["hello", "finish_cell", "cancel", "invoke"]
    );
    assert_eq!(cu_core::uds::dispatch::ADMIN_MESSAGE_TYPE, "admin");
    let service = Service::start()?;
    let token = service.token()?;
    let approval = service.approval()?;

    // Act: parse failures, non-objects, empty objects and a non-string type close with no reply.
    let malformed_closed = raw_close(&service, b"not json")?;
    let non_object_closed = raw_close(&service, b"[]")?;
    let empty_object_closed = raw_close(&service, b"{}")?;
    let missing_type_closed = raw_close(&service, br#"{"id":1}"#)?;
    let non_string_type_closed = raw_close(&service, br#"{"type":5}"#)?;

    // Act: pre-auth non-hello known types return unauthorized and close.
    let pre_auth_invoke = wire_failure(&service, &json!({"type": "invoke", "id": "pre-invoke"}))?;
    let pre_auth_cancel = wire_failure(&service, &json!({"type": "cancel", "id": "pre-cancel"}))?;
    let pre_auth_finish = wire_failure(
        &service,
        &json!({"type": "finish_cell", "id": "pre-finish"}),
    )?;
    let pre_auth_admin = wire_failure(&service, &json!({"type": "admin", "id": "pre-admin"}))?;

    // Act: unknown types return the admission refusal and close, before and after auth.
    let unknown_pre_auth = wire_failure(&service, &json!({"type": "bogus", "id": 3}))?;
    let (mut unknown_stream, _unknown_session) = authenticated_stream(&service, "hello-unknown")?;
    let unknown_post_auth = send_message(&mut unknown_stream, &json!({"type": "bogus", "id": 4}))?;
    let unknown_post_auth_closed = is_closed(&mut unknown_stream);

    // Act: post-auth source types are routed; cancel misses and finish_cell stays a typed refusal.
    let (mut cancel_stream, cancel_session) = authenticated_stream(&service, "hello-cancel")?;
    let cancel_reply = send_message(&mut cancel_stream, &json!({"type": "cancel", "id": 5}))?;
    let cancel_follow_up = send_message(
        &mut cancel_stream,
        &invoke_message(&cancel_session, &approval, json!({})),
    )?;
    let (mut finish_stream, finish_session) = authenticated_stream(&service, "hello-finish")?;
    let finish_reply = send_message(&mut finish_stream, &json!({"type": "finish_cell", "id": 6}))?;
    let finish_follow_up = send_message(
        &mut finish_stream,
        &invoke_message(&finish_session, &approval, json!({})),
    )?;

    // Act: admin is accepted additively and reaches the admin boundary.
    let (mut admin_stream, admin_session) = authenticated_stream(&service, "hello-admin")?;
    let admin_reply = send_message(&mut admin_stream, &json!({"type": "admin", "id": 7}))?;
    let admin_follow_up = send_message(
        &mut admin_stream,
        &invoke_message(&admin_session, &approval, json!({})),
    )?;

    // Act: a hello without an id gets JSON null echoed.
    let mut null_stream = service.connect()?;
    let null_reply = send_message(&mut null_stream, &hello_without_id(&token))?;

    // Act: the optional hello UUID fields are validated.
    let recording = wire_failure(
        &service,
        &merged(
            hello_request("uuid-recording", &token),
            json!({"recording_task_id": "not-a-uuid"}),
        ),
    )?;
    let recording_number = wire_failure(
        &service,
        &merged(
            hello_request("uuid-recording-number", &token),
            json!({"recording_task_id": 7}),
        ),
    )?;
    let observation = wire_failure(
        &service,
        &merged(
            hello_request("uuid-observation", &token),
            json!({"observation_context": "not-a-uuid"}),
        ),
    )?;
    let mut uuid_stream = service.connect()?;
    let valid_reply = send_message(
        &mut uuid_stream,
        &merged(
            hello_request("uuid-valid", &token),
            json!({"recording_task_id": "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1"}),
        ),
    )?;

    // Act: the cu-core envelope parser enforces the same contract directly.
    let parsed_hello = cu_core::uds::dispatch::parse_envelope(br#"{"type":"hello"}"#, false);
    let parsed_admin = cu_core::uds::dispatch::parse_envelope(br#"{"type":"admin","id":9}"#, true);
    let parsed_pre_auth =
        cu_core::uds::dispatch::parse_envelope(br#"{"type":"invoke","id":7}"#, false);
    let parsed_unknown =
        cu_core::uds::dispatch::parse_envelope(br#"{"type":"bogus","id":3}"#, true);
    let parsed_closed = cu_core::uds::dispatch::parse_envelope(b"{}", false);

    // Assert: closing rules.
    assert!(malformed_closed);
    assert!(non_object_closed);
    assert!(empty_object_closed);
    assert!(missing_type_closed);
    assert!(non_string_type_closed);

    // Assert: pre-auth refusals.
    assert_eq!(pre_auth_invoke.0["error_code"], json!("unauthorized"));
    assert_eq!(pre_auth_invoke.0["error"], json!("hello required"));
    assert_eq!(pre_auth_invoke.0["id"], json!("pre-invoke"));
    assert!(pre_auth_invoke.1);
    assert_eq!(pre_auth_cancel.0["error_code"], json!("unauthorized"));
    assert_eq!(pre_auth_cancel.0["error"], json!("hello required"));
    assert!(pre_auth_cancel.1);
    assert_eq!(pre_auth_finish.0["error_code"], json!("unauthorized"));
    assert_eq!(pre_auth_finish.0["error"], json!("hello required"));
    assert!(pre_auth_finish.1);
    assert_eq!(pre_auth_admin.0["error_code"], json!("unauthorized"));
    assert_eq!(pre_auth_admin.0["error"], json!("hello required"));
    assert!(pre_auth_admin.1);

    // Assert: unknown types.
    assert_eq!(unknown_pre_auth.0["id"], json!(3));
    assert_eq!(unknown_pre_auth.0["error_code"], json!("invalid_request"));
    assert_eq!(
        unknown_pre_auth.0["error"],
        json!("hello, matching session_id, and supported method required")
    );
    assert!(unknown_pre_auth.1);
    assert_eq!(unknown_post_auth["id"], json!(4));
    assert_eq!(unknown_post_auth["error_code"], json!("invalid_request"));
    assert_eq!(
        unknown_post_auth["error"],
        json!("hello, matching session_id, and supported method required")
    );
    assert!(unknown_post_auth_closed);

    // Assert: known source types and admin route without closing.
    assert_eq!(cancel_reply["error_code"], json!("request_not_found"));
    assert_eq!(cancel_reply["error"], json!("request is not in flight"));
    assert_eq!(cancel_follow_up["ok"], json!(true));
    assert_eq!(finish_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        finish_reply["error"],
        json!("finish_cell requires a live menu owner and no in-flight requests")
    );
    assert_eq!(finish_follow_up["ok"], json!(true));
    assert_eq!(admin_reply["error_code"], json!("invalid_request"));
    assert_eq!(admin_reply["error"], json!("admin_version must be 1"));
    assert_eq!(admin_follow_up["ok"], json!(true));

    // Assert: null id default and optional UUID rules.
    assert_eq!(null_reply.get("id"), Some(&Value::Null));
    assert_eq!(null_reply["ok"], json!(true));
    assert_eq!(recording.0["error_code"], json!("invalid_request"));
    assert_eq!(
        recording.0["error"],
        json!("recording_task_id must be a UUID")
    );
    assert_eq!(recording.0["error"].as_str().map(str::len), Some(32));
    assert!(recording.1);
    assert_eq!(
        recording_number.0["error"],
        json!("recording_task_id must be a UUID")
    );
    assert!(recording_number.1);
    assert_eq!(observation.0["error_code"], json!("invalid_request"));
    assert_eq!(
        observation.0["error"],
        json!("observation_context must be a UUID")
    );
    assert!(observation.1);
    assert_eq!(valid_reply["ok"], json!(true));

    // Assert: direct envelope parsing.
    assert_eq!(
        parsed_hello.map(|envelope| (envelope.kind, envelope.id)),
        Ok(("hello".to_owned(), cu_core::uds::json::RpcId::Null))
    );
    assert_eq!(
        parsed_admin.map(|envelope| (envelope.kind, envelope.id)),
        Ok((
            "admin".to_owned(),
            cu_core::uds::json::RpcId::Number(serde_json::Number::from(9))
        ))
    );
    assert_eq!(
        parsed_pre_auth.err(),
        Some(cu_core::uds::dispatch::EnvelopeError::Unauthorized {
            id: cu_core::uds::json::RpcId::Number(serde_json::Number::from(7)),
            message: "hello required",
        })
    );
    assert_eq!(
        parsed_unknown.err(),
        Some(cu_core::uds::dispatch::EnvelopeError::InvalidRequest {
            id: cu_core::uds::json::RpcId::Number(serde_json::Number::from(3)),
            message: "hello, matching session_id, and supported method required",
        })
    );
    assert_eq!(
        parsed_closed.err(),
        Some(cu_core::uds::dispatch::EnvelopeError::CloseNoReply)
    );
    Ok(())
}

#[test]
fn uds15_invoke_gate_order() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real authenticated connection.
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, _context) = hello(&service, None)?;
    assert_eq!(cu_core::uds::invoke::method_tag("list_apps"), 0);
    assert_eq!(
        cu_core::uds::invoke::method_tag("bogus"),
        cu_core::tools::registry::UNKNOWN_TOOL_SENTINEL
    );
    assert_eq!(cu_core::tools::registry::UNKNOWN_TOOL_SENTINEL, 0x15);

    // Act: each gate wins over the gates that follow it.
    let empty_request_id = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({
                "request_id": "",
                "session_id": "other",
                "method": "bogus",
                "deadline_ms": 0,
                "arguments": [],
            }),
        ),
    )?;
    let wrong_session = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({
                "session_id": "other",
                "method": "bogus",
                "deadline_ms": 0,
                "arguments": [],
            }),
        ),
    )?;
    let unknown_method = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"method": "bogus", "deadline_ms": 0, "arguments": []}),
        ),
    )?;
    let bad_deadline = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"deadline_ms": 0, "arguments": []}),
        ),
    )?;
    let bad_arguments = send_message(
        &mut stream,
        &invoke_message(&session_id, &approval, json!({"arguments": []})),
    )?;
    let absent_arguments = send_message(
        &mut stream,
        &without(
            invoke_message(&session_id, &approval, json!({})),
            "arguments",
        ),
    )?;
    let first_request = send_message(
        &mut stream,
        &invoke_message(&session_id, &approval, json!({"request_id": "req-reuse"})),
    )?;
    let reused_request = send_message(
        &mut stream,
        &invoke_message(&session_id, &approval, json!({"request_id": "req-reuse"})),
    )?;

    // Act: the direct gate pins duplicate, approval, deadline and arguments order.
    let mut duplicate_core = cu_core::uds::invoke::Session::new();
    duplicate_core.authenticate(session_id.clone());
    let _duplicate_reservation = duplicate_core.reserve("req-dup");
    let duplicate_over_deadline = cu_core::uds::invoke::admit(
        &mut duplicate_core,
        &object_of(invoke_message(
            &session_id,
            &approval,
            json!({
                "request_id": "req-dup",
                "deadline_ms": 0,
                "arguments": [],
            }),
        )),
    );
    let mut approval_core = cu_core::uds::invoke::Session::new();
    approval_core.authenticate(session_id.clone());
    let approval_rejection = |_: &str, _: Option<&str>| {
        Err(cu_core::uds::dispatch::ProtocolError::approval_required(
            "approval_token is invalid or missing",
        ))
    };
    let approval_over_deadline = cu_core::uds::invoke::admit_with(
        &mut approval_core,
        &object_of(invoke_message(
            &session_id,
            &approval,
            json!({
                "request_id": "req-approval",
                "deadline_ms": 0,
                "arguments": [],
            }),
        )),
        approval_rejection,
    );
    let mut approval_duplicate_core = cu_core::uds::invoke::Session::new();
    approval_duplicate_core.authenticate(session_id.clone());
    let _approval_reservation = approval_duplicate_core.reserve("req-dup-approval");
    let duplicate_over_approval = cu_core::uds::invoke::admit_with(
        &mut approval_duplicate_core,
        &object_of(invoke_message(
            &session_id,
            &approval,
            json!({
                "request_id": "req-dup-approval",
                "deadline_ms": 0,
                "arguments": [],
            }),
        )),
        approval_rejection,
    );
    let mut admitted_session = cu_core::uds::invoke::Session::new();
    admitted_session.authenticate("session-admitted".to_owned());
    let admitted_result = cu_core::uds::invoke::admit(
        &mut admitted_session,
        &without_object(
            invoke_message(
                "session-admitted",
                &approval,
                json!({"request_id": "req-admitted", "deadline_ms": 250}),
            ),
            "arguments",
        ),
    );
    let admitted_request = admitted_result?;

    // Assert: real socket gate order.
    assert_eq!(empty_request_id["error_code"], json!("invalid_request"));
    assert_eq!(
        empty_request_id["error"],
        json!("request_id must be a non-empty string")
    );
    assert_eq!(wrong_session["error_code"], json!("invalid_request"));
    assert_eq!(wrong_session["error"], json!("session_id does not match"));
    assert_eq!(unknown_method["error_code"], json!("invalid_request"));
    assert_eq!(unknown_method["error"], json!("unsupported method"));
    assert_eq!(bad_deadline["error_code"], json!("invalid_request"));
    assert_eq!(
        bad_deadline["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(bad_arguments["error_code"], json!("invalid_request"));
    assert_eq!(bad_arguments["error"], json!("arguments must be an object"));
    assert_eq!(absent_arguments["ok"], json!(true));
    assert_eq!(first_request["ok"], json!(true));
    assert_eq!(reused_request["ok"], json!(true));

    // Assert: duplicate guard wins over deadline and approval.
    assert_eq!(
        duplicate_over_deadline,
        Err(cu_core::uds::dispatch::ProtocolError::duplicate_request(
            "request_id is already in flight"
        ))
    );
    let duplicate_error = duplicate_over_deadline.as_ref().err();
    assert_eq!(
        duplicate_error.map(|error| error.code()),
        Some("duplicate_request")
    );
    assert_eq!(
        duplicate_error.map(|error| error.message()),
        Some("request_id is already in flight")
    );
    assert_eq!(duplicate_error.map(|error| error.message().len()), Some(31));
    assert_eq!(
        duplicate_over_approval,
        Err(cu_core::uds::dispatch::ProtocolError::duplicate_request(
            "request_id is already in flight"
        ))
    );

    // Assert: approval wins over deadline and arguments.
    assert_eq!(
        approval_over_deadline,
        Err(cu_core::uds::dispatch::ProtocolError::approval_required(
            "approval_token is invalid or missing"
        ))
    );
    let approval_error = approval_over_deadline.as_ref().err();
    assert_eq!(
        approval_error.map(|error| error.code()),
        Some("approval_required")
    );
    assert_eq!(approval_error.map(|error| error.message().len()), Some(36));

    // Assert: a valid admission re-encodes the empty arguments and registers pending.
    assert_eq!(admitted_request.request_id, "req-admitted");
    assert_eq!(admitted_request.method, "subscribe_system_state");
    assert_eq!(admitted_request.arguments, Map::new());
    assert_eq!(admitted_request.deadline_ms, 250);
    assert!(admitted_session.pending().is_in_flight("req-admitted"));
    Ok(())
}

#[test]
fn uds19_pending_and_logical_close() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real service connection and the direct pending registry.
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, _context) = hello(&service, None)?;

    // Act: completed requests leave the request id reusable; a logical close keeps serving.
    let first_reply = send_message(
        &mut stream,
        &invoke_message(&session_id, &approval, json!({"request_id": "req-uds19"})),
    )?;
    let second_reply = send_message(
        &mut stream,
        &invoke_message(&session_id, &approval, json!({"request_id": "req-uds19"})),
    )?;
    drop(stream);
    let (mut after_close, after_session, _context) = hello(&service, None)?;
    let after_reply = send_message(
        &mut after_close,
        &invoke_message(
            &after_session,
            &approval,
            json!({"request_id": "req-after-close"}),
        ),
    )?;

    // Act: logical close is idempotent and never closes the stream.
    let mut pending = cu_core::uds::pending::Pending::new();
    pending.register("inflight");
    pending.register("completed");
    pending.complete("completed");
    let (client, mut peer) = UnixStream::pair()?;
    let mut connection = cu_core::uds::conn::Connection::new(client);
    connection.close(&mut pending);
    connection.logical_close(&mut pending);
    connection.io_mut().write_all(b"x")?;
    let mut byte = [0_u8; 1];
    peer.read_exact(&mut byte)?;

    // Act: the direct pending duplicate guard refuses an in-flight request id.
    let mut core = cu_core::uds::invoke::Session::new();
    core.authenticate("session-uds19".to_owned());
    let _reserved = core.reserve("req-inflight");
    let duplicate = cu_core::uds::invoke::admit(
        &mut core,
        &object_of(invoke_message(
            "session-uds19",
            &approval,
            json!({"request_id": "req-inflight"}),
        )),
    );

    // Assert: the real server survived the client disconnect and reused the id.
    assert_eq!(first_reply["ok"], json!(true));
    assert_eq!(second_reply["ok"], json!(true));
    assert_eq!(after_reply["ok"], json!(true));

    // Assert: logical close marks only non-completed entries and keeps them.
    assert_eq!(byte[0], b'x');
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.cancelled_reason("inflight"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("completed"), None);
    assert!(
        pending
            .entry("inflight")
            .is_some_and(|entry| !entry.completed())
    );
    assert!(
        pending
            .entry("completed")
            .is_some_and(|entry| entry.completed())
    );

    // Assert: duplicate detection refuses the in-flight request id.
    assert_eq!(
        duplicate,
        Err(cu_core::uds::dispatch::ProtocolError::duplicate_request(
            "request_id is already in flight"
        ))
    );
    Ok(())
}

fn deadline_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn mock_clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn diagnostics_keys() -> Vec<String> {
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

fn cancelled_interruption(outcome: CancelOutcome) -> Result<String, Box<dyn std::error::Error>> {
    match outcome {
        CancelOutcome::Cancelled {
            reply: _,
            interruption,
        } => Ok(interruption),
        CancelOutcome::NotFound(error) => {
            Err(io::Error::other(format!("expected cancelled, got {error:?}")).into())
        }
    }
}

fn expired_interruption(outcome: DeadlineOutcome) -> Result<String, Box<dyn std::error::Error>> {
    match outcome {
        DeadlineOutcome::Expired {
            reply: _,
            interruption,
        } => Ok(interruption),
        other => Err(io::Error::other(format!("expected expired, got {other:?}")).into()),
    }
}

fn assert_diagnostics_line(
    line: &str,
    request_id: &str,
    method: &str,
    reason: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(line.matches('\n').count(), 1);
    assert!(line.ends_with('\n'));
    let value: Value = serde_json::from_str(line)?;
    assert_eq!(keys(&value)?, diagnostics_keys());
    assert_eq!(value["request_id"], json!(request_id));
    assert_eq!(value["method"], json!(method));
    assert_eq!(value["error_code"], json!(reason));
    assert_eq!(value["stage"], json!("queue"));
    assert_eq!(value["queue_ms"], json!(0));
    assert_eq!(value["permission_ms"], json!(0));
    assert_eq!(value["ax_ms"], json!(0));
    assert_eq!(value["capture_ms"], json!(0));
    Ok(())
}

#[test]
fn uds16_deadline_gate_and_default() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the pinned fixture records the source accepting an absent deadline.
    let fixture = deadline_fixture()?;
    let cases = fixture["cases"]
        .as_array()
        .ok_or_else(|| io::Error::other("cases"))?;
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0]["deadline_ms"], json!("absent"));
    let observation = cases[0]["observation"]
        .as_str()
        .ok_or_else(|| io::Error::other("observation"))?;
    assert!(observation.contains("accepted and dispatched"));
    let asserts = fixture["asserts"]
        .as_str()
        .ok_or_else(|| io::Error::other("asserts"))?;
    assert!(asserts.contains("absent deadline_ms is accepted (no invalid_request)"));
    assert_eq!(cases[1]["deadline_ms"], json!(1000));

    // Arrange: the new positive deadline seam (D-24/RD-24 strict target).
    let positive_one = Deadline::start(Duration::ZERO, 1);
    let positive_thousand = Deadline::start(Duration::ZERO, 1000);
    let zero = Deadline::start(Duration::ZERO, 0);
    let negative = Deadline::start(Duration::ZERO, -1);
    assert_eq!(positive_one.expires(), Some(Duration::from_millis(1)));
    assert_eq!(
        positive_thousand.expires(),
        Some(Duration::from_millis(1000))
    );
    assert_eq!(zero.expires(), None);
    assert_eq!(negative.expires(), None);

    // Arrange: a real service connection.
    let service = Service::start()?;
    let approval = service.approval()?;
    let (mut stream, session_id, _context) = hello(&service, None)?;

    // Act: absent and non-positive deadlines are refused; a positive one dispatches.
    let absent = send_message(
        &mut stream,
        &without(
            invoke_message(
                &session_id,
                &approval,
                json!({"request_id": "req-deadline-absent"}),
            ),
            "deadline_ms",
        ),
    )?;
    let zero_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-zero", "deadline_ms": 0}),
        ),
    )?;
    let negative_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-negative", "deadline_ms": -1}),
        ),
    )?;
    let min_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-min", "deadline_ms": i64::MIN}),
        ),
    )?;
    let float_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-float", "deadline_ms": 1.5}),
        ),
    )?;
    let string_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-string", "deadline_ms": "1000"}),
        ),
    )?;
    let positive_reply = send_message(
        &mut stream,
        &invoke_message(
            &session_id,
            &approval,
            json!({"request_id": "req-deadline-positive", "deadline_ms": 5000}),
        ),
    )?;

    // Assert: the target is strict (fixed divergence D-24/RD-24, no service default).
    assert_eq!(absent["error_code"], json!("invalid_request"));
    assert_eq!(
        absent["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(absent["error"].as_str().map(str::len), Some(38));
    assert_eq!(zero_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        zero_reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(negative_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        negative_reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(min_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        min_reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(float_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        float_reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(string_reply["error_code"], json!("invalid_request"));
    assert_eq!(
        string_reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(positive_reply["ok"], json!(true));
    Ok(())
}

#[test]
fn uds18_interruption_json_line() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the frozen reason literals and one default diagnostics line.
    let disconnected_line = record("req-1", "list_apps", REASON_DISCONNECTED);
    let cancelled_line = record("req-2", "get_app_state", REASON_CANCELLED);
    let deadline_line = record("req-3", "type_text", REASON_DEADLINE_EXCEEDED);
    let custom = Diagnostics {
        stage: "ax".to_owned(),
        queue_ms: 12,
        permission_ms: 3,
        ax_ms: 45,
        capture_ms: 6,
    };
    let custom_line = record_with("req-4", "click", REASON_DEADLINE_EXCEEDED, &custom);

    // Assert: the three reason literals, compact shape and frozen key set.
    assert_eq!(REASON_DISCONNECTED, "disconnected");
    assert_eq!(REASON_CANCELLED, "cancelled");
    assert_eq!(REASON_DEADLINE_EXCEEDED, "deadline_exceeded");
    assert_diagnostics_line(&disconnected_line, "req-1", "list_apps", "disconnected")?;
    assert_diagnostics_line(&cancelled_line, "req-2", "get_app_state", "cancelled")?;
    assert_diagnostics_line(&deadline_line, "req-3", "type_text", "deadline_exceeded")?;
    let custom_value: Value = serde_json::from_str(&custom_line)?;
    assert_eq!(keys(&custom_value)?, diagnostics_keys());
    assert_eq!(custom_value["stage"], json!("ax"));
    assert_eq!(custom_value["queue_ms"], json!(12));
    assert_eq!(custom_value["permission_ms"], json!(3));
    assert_eq!(custom_value["ax_ms"], json!(45));
    assert_eq!(custom_value["capture_ms"], json!(6));
    assert_eq!(custom_line.matches('\n').count(), 1);
    assert!(!custom_line.contains(": "));
    assert!(!custom_line.contains(", "));

    // Arrange: a disconnect with two live requests and one completed request.
    let mut pending = Pending::new();
    pending.register_request("req-a", "list_apps");
    pending.register_request("req-b", "get_app_state");
    pending.register_request("req-done", "list_apps");
    pending.complete("req-done");
    let (server_socket, _client_socket) = UnixStream::pair()?;
    let mut connection = Connection::new(server_socket);
    let disconnect_clock = mock_clock_at(250);

    // Act: close emits one line per non-completed pending request.
    let closed_lines = connection.close_with_clock(&mut pending, &disconnect_clock);

    // Assert: two disconnected lines, entries left in place and input closed.
    assert_eq!(closed_lines.len(), 2);
    assert_diagnostics_line(&closed_lines[0], "req-a", "list_apps", "disconnected")?;
    assert_diagnostics_line(&closed_lines[1], "req-b", "get_app_state", "disconnected")?;
    assert_eq!(pending.len(), 3);
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-b"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-done"), None);
    assert_eq!(
        pending.entry("req-a").and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(250).as_nanos())
    );
    assert!(pending.input_session().is_closed());

    // Arrange: one cancel hit over the core contract.
    let mut cancel_core = Session::new();
    cancel_core.authenticate("session-18".to_owned());
    let cancel_invoke = object_of(json!({
        "type": "invoke",
        "id": 1,
        "request_id": "req-cancel",
        "session_id": "session-18",
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 1000,
    }));
    let _cancel_request = admit(&mut cancel_core, &cancel_invoke)?;
    let cancel_clock = mock_clock_at(500);

    // Act: cancel emits the cancelled line exactly once.
    let cancelled_outcome = cancel(
        &mut cancel_core,
        &RpcId::Null,
        &object_of(json!({
            "type": "cancel",
            "id": 2,
            "request_id": "req-cancel",
            "session_id": "session-18",
        })),
        &cancel_clock,
    );
    let cancelled_line = cancelled_interruption(cancelled_outcome)?;
    let mut second_clock = MockClock::new();
    second_clock.expect_now().times(0);
    let _second_cancel = cancel(
        &mut cancel_core,
        &RpcId::Null,
        &object_of(json!({
            "type": "cancel",
            "id": 3,
            "request_id": "req-cancel",
            "session_id": "session-18",
        })),
        &second_clock,
    );

    // Arrange: one deadline expiry over the core contract.
    let mut deadline_core = Session::new();
    deadline_core.authenticate("session-18-deadline".to_owned());
    let deadline_invoke = object_of(json!({
        "type": "invoke",
        "id": 4,
        "request_id": "req-deadline",
        "session_id": "session-18-deadline",
        "method": "type_text",
        "arguments": {},
        "deadline_ms": 10,
    }));
    let deadline_request = admit(&mut deadline_core, &deadline_invoke)?;
    let deadline_timer = Deadline::start(Duration::ZERO, deadline_request.deadline_ms);
    let deadline_clock = mock_clock_at(20);

    // Act: expiry emits the deadline_exceeded line exactly once.
    let deadline_outcome = complete(
        deadline_core.pending_mut(),
        &RpcId::Null,
        &deadline_request,
        "session-18-deadline",
        &deadline_timer,
        &deadline_clock,
    );
    let deadline_line = expired_interruption(deadline_outcome)?;
    assert!(!deadline_core.pending_mut().try_complete("req-deadline"));

    // Assert: the expiry line has the frozen key set and the 17-byte reason.
    assert_diagnostics_line(
        &deadline_line,
        "req-deadline",
        "type_text",
        ERROR_CODE_DEADLINE_EXCEEDED,
    )?;
    assert_eq!(deadline_line.matches('\n').count(), 1);

    // Assert: exactly one line per interrupted request across the three reasons.
    let all_lines = [
        closed_lines[0].as_str(),
        closed_lines[1].as_str(),
        cancelled_line.as_str(),
        deadline_line.as_str(),
    ];
    assert_eq!(all_lines.len(), 4);
    assert_eq!(all_lines[0].matches('\n').count(), 1);
    assert_eq!(all_lines[1].matches('\n').count(), 1);
    assert_eq!(all_lines[2].matches('\n').count(), 1);
    assert_eq!(all_lines[3].matches('\n').count(), 1);
    assert_eq!(ERROR_DEADLINE_EXCEEDED_LEN, 79);
    assert_eq!(ERROR_DEADLINE_EXCEEDED.len(), 79);
    Ok(())
}

const MENU_OBSERVATION: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";
const MENU_OTHER_OBSERVATION: &str = "AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE";
const MENU_RECORDING: &str = "0F0E0D0C-0B0A-4908-8706-050403020100";
const MENU_OTHER_RECORDING: &str = "11111111-2222-4333-8444-555555555555";
const MENU_UNKNOWN_TOKEN: &str =
    "01234567-89AB-4CDE-8F01-23456789ABCD01234567-89AB-4CDE-8F01-23456789ABCD";
const MENU_OWNER_ERROR: &str =
    "context menu owner is unavailable or belongs to another observation context";
const MENU_INVOKE_BLOCKED: &str = "owner and finished-cell connections cannot invoke tools";

fn menu_hello(id: &str, token: &str, recording: &str, owner: &str) -> Value {
    merged(
        hello_request(id, token),
        json!({
            "observation_context": MENU_OBSERVATION,
            "recording_task_id": recording,
            "context_menu_owner": owner,
        }),
    )
}

fn assert_menu_token_shape(token: &str) {
    assert_eq!(token.len(), 72);
    assert!(
        token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte) || byte == b'-')
    );
    assert_eq!(
        token.chars().filter(|character| *character == '-').count(),
        8
    );
    let first = token.get(..36).unwrap_or_default();
    let second = token.get(36..).unwrap_or_default();
    assert_eq!(first.len(), 36);
    assert_eq!(second.len(), 36);
    assert!(cu_core::uds::is_uuid(first), "the first UUID parses");
    assert!(cu_core::uds::is_uuid(second), "the second UUID parses");
}

#[test]
fn uds28_menu_owner_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: one real service and the two owner connections.
    let service = Service::start()?;
    let token = service.token()?;
    let approval = service.approval()?;
    let mut owner = service.connect()?;
    let mut owner_b = service.connect()?;

    // Act: create mints a 72-character token on each owner connection.
    let create = send_message(
        &mut owner,
        &menu_hello("menu-create", &token, MENU_RECORDING, "create"),
    )?;
    let owner_token = create
        .get("context_menu_owner")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::other("hello has no context_menu_owner"))?
        .to_owned();
    let owner_session = create["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let create_b = send_message(
        &mut owner_b,
        &menu_hello("menu-create-b", &token, MENU_RECORDING, "create"),
    )?;
    let owner_b_token = create_b
        .get("context_menu_owner")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::other("second hello has no context_menu_owner"))?
        .to_owned();

    // Act: a matching session adopts the existing token and may invoke.
    let mut adopter = service.connect()?;
    let adopt = send_message(
        &mut adopter,
        &menu_hello("menu-adopt", &token, MENU_RECORDING, &owner_token),
    )?;
    let adopt_session = adopt["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("adopted hello has no session_id"))?
        .to_owned();
    let adopt_invoke = send_message(
        &mut adopter,
        &invoke_message(
            &adopt_session,
            &approval,
            json!({"request_id": "req-adopted"}),
        ),
    )?;
    let owner_invoke = send_message(
        &mut owner,
        &invoke_message(
            &owner_session,
            &approval,
            json!({"request_id": "req-owner"}),
        ),
    )?;

    // Act: every mismatched or invalid owner is refused and closes.
    let wrong_recording = wire_failure(
        &service,
        &menu_hello(
            "menu-bad-recording",
            &token,
            MENU_OTHER_RECORDING,
            &owner_token,
        ),
    )?;
    let wrong_context = wire_failure(
        &service,
        &merged(
            hello_request("menu-bad-context", &token),
            json!({
                "observation_context": MENU_OTHER_OBSERVATION,
                "recording_task_id": MENU_RECORDING,
                "context_menu_owner": owner_token,
            }),
        ),
    )?;
    let unknown = wire_failure(
        &service,
        &menu_hello("menu-unknown", &token, MENU_RECORDING, MENU_UNKNOWN_TOKEN),
    )?;
    let malformed = wire_failure(
        &service,
        &menu_hello("menu-malformed", &token, MENU_RECORDING, "not-a-token"),
    )?;
    let non_string = wire_failure(
        &service,
        &merged(
            hello_request("menu-non-string", &token),
            json!({
                "observation_context": MENU_OBSERVATION,
                "recording_task_id": MENU_RECORDING,
                "context_menu_owner": 7,
            }),
        ),
    )?;

    // Act: closing the owner removes only its owned token.
    send_value(&mut owner, &json!({}))?;
    let owner_closed = is_closed(&mut owner);
    let after_close = wire_failure(
        &service,
        &menu_hello("menu-after-close", &token, MENU_RECORDING, &owner_token),
    )?;
    let mut adopter_b = service.connect()?;
    let adopt_b = send_message(
        &mut adopter_b,
        &menu_hello("menu-adopt-b", &token, MENU_RECORDING, &owner_b_token),
    )?;

    // Assert: the two tokens are uppercase pairs of UUIDs and the create reply echoes one.
    assert_eq!(create["ok"], json!(true));
    assert_eq!(create_b["ok"], json!(true));
    assert_menu_token_shape(&owner_token);
    assert_menu_token_shape(&owner_b_token);

    // Assert: adoption succeeds with the matching recording task and omits the token echo.
    assert_eq!(adopt["ok"], json!(true));
    assert_eq!(adopt.get("context_menu_owner"), None);
    assert_eq!(adopt_invoke["ok"], json!(true));
    assert_eq!(adopt_b["ok"], json!(true));

    // Assert: an owner connection cannot invoke tools.
    assert_eq!(owner_invoke["ok"], json!(false));
    assert_eq!(owner_invoke["error_code"], json!("invalid_request"));
    assert_eq!(owner_invoke["error"], json!(MENU_INVOKE_BLOCKED));
    assert_eq!(MENU_INVOKE_BLOCKED.len(), 55);

    // Assert: each invalid owner is invalid_menu_owner and closes the connection.
    assert_eq!(wrong_recording.0["error_code"], json!("invalid_menu_owner"));
    assert_eq!(wrong_recording.0["error"], json!(MENU_OWNER_ERROR));
    assert_eq!(MENU_OWNER_ERROR.len(), 75);
    assert!(wrong_recording.1);
    assert_eq!(wrong_context.0["error_code"], json!("invalid_menu_owner"));
    assert!(wrong_context.1);
    assert_eq!(unknown.0["error_code"], json!("invalid_menu_owner"));
    assert!(unknown.1);
    assert_eq!(malformed.0["error_code"], json!("invalid_menu_owner"));
    assert!(malformed.1);
    assert_eq!(non_string.0["error_code"], json!("invalid_menu_owner"));
    assert!(non_string.1);

    // Assert: closing the owner removes its token and leaves the other owner live.
    assert!(owner_closed);
    assert_eq!(after_close.0["error_code"], json!("invalid_menu_owner"));
    assert!(after_close.1);
    assert_eq!(adopt_b["ok"], json!(true));
    Ok(())
}

const APPROVAL_ERROR: &str = "approval_token is invalid or missing";

fn approval_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/uds/approval-policy.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn approval_invoke(
    session_id: &str,
    request_id: &str,
    method: &str,
    approval_token: Option<&str>,
) -> Value {
    let request = json!({
        "type": "invoke",
        "id": request_id,
        "request_id": request_id,
        "session_id": session_id,
        "method": method,
        "arguments": {},
        "deadline_ms": 5000,
    });
    match approval_token {
        Some(token) => merged(request, json!({"approval_token": token})),
        None => request,
    }
}

fn send_read_raw(
    stream: &mut UnixStream,
    value: &Value,
) -> Result<(Vec<u8>, Value), Box<dyn std::error::Error>> {
    send_value(stream, value)?;
    let body = cu_core::uds::frame::FrameCodec::read_frame(stream)?;
    let parsed: Value = serde_json::from_slice(&body)?;
    Ok((body, parsed))
}

#[test]
fn uds25_approval_policy() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the U-09 fixture pins the source policy and the exempt set.
    let policy = approval_fixture()?;
    let exempt_items = policy["observed"]["approval_exempt_tools"]
        .as_array()
        .ok_or_else(|| io::Error::other("approval_exempt_tools"))?;
    let exempt: Vec<&str> = exempt_items.iter().filter_map(Value::as_str).collect();
    let source_flag = policy["observed"]["requires_approval_token"]
        .as_bool()
        .ok_or_else(|| io::Error::other("source requires_approval_token"))?;
    let source_without = policy["observed"]["invoke_without_token"]
        .as_str()
        .ok_or_else(|| io::Error::other("invoke_without_token"))?;
    let exemption = policy["static"]["get_window_state_exemption"]
        .as_str()
        .ok_or_else(|| io::Error::other("get_window_state_exemption"))?;
    assert!(!source_flag);
    assert_eq!(source_without, "admitted");
    assert_eq!(exempt, cu_core::uds::approval::EXEMPT_TOOLS.to_vec());
    assert!(exemption.contains("unrecovered"));
    let service = Service::start()?;
    let runtime_token = service.token()?;
    let approval_secret = service.approval()?;
    let approval_mode = std::fs::metadata(service.approval_path())?
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(approval_mode, 0o600);
    assert_eq!(approval_secret.len(), 36);
    assert!(cu_core::uds::is_uuid(&approval_secret));
    assert_ne!(approval_secret, runtime_token);
    let mut stream = service.connect()?;

    // Act: the hello reply advertises the on-by-default policy and leaks no secret.
    send_value(&mut stream, &hello_request("hello-uds25", &runtime_token))?;
    let hello_body = cu_core::uds::frame::FrameCodec::read_frame(&mut stream)?;
    let hello: Value = serde_json::from_slice(&hello_body)?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?;
    assert_eq!(
        hello["capabilities"]["requires_approval_token"],
        json!(true)
    );
    assert!(!String::from_utf8_lossy(&hello_body).contains(approval_secret.as_str()));

    let (_list_apps_body, list_apps) = send_read_raw(
        &mut stream,
        &approval_invoke(session_id, "req-approval-list-apps", "list_apps", None),
    )?;
    let (_app_state_body, app_state) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-get-app-state",
            "get_app_state",
            None,
        ),
    )?;
    let (window_body, window) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-get-window-state",
            "get_window_state",
            None,
        ),
    )?;
    let (_windows_body, windows) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-list-windows",
            "list_windows",
            None,
        ),
    )?;
    let (_wrong_body, wrong) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-wrong",
            "get_window_state",
            Some("00000000-0000-4000-8000-000000000000"),
        ),
    )?;
    let (_runtime_body, runtime_as_approval) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-runtime-token",
            "get_window_state",
            Some(runtime_token.as_str()),
        ),
    )?;
    let (short_body, short) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-short",
            "get_window_state",
            Some("short-token"),
        ),
    )?;
    let (admitted_body, admitted) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-admitted",
            "get_window_state",
            Some(approval_secret.as_str()),
        ),
    )?;
    let (_admitted_windows_body, admitted_windows) = send_read_raw(
        &mut stream,
        &approval_invoke(
            session_id,
            "req-approval-admitted-list-windows",
            "list_windows",
            Some(approval_secret.as_str()),
        ),
    )?;

    // Assert: the exempt tools admit without a token.
    assert_eq!(list_apps["ok"], json!(true));
    assert_eq!(list_apps.get("error_code"), None);
    assert_ne!(app_state["error_code"], json!("approval_required"));
    assert!(app_state.get("value").is_some());

    // Assert: every non-exempt tool requires the distinct approval secret.
    assert_eq!(window["error_code"], json!("approval_required"));
    assert_eq!(window["error"], json!(APPROVAL_ERROR));
    assert_eq!(window["error"].as_str().map(str::len), Some(36));
    assert!(!String::from_utf8_lossy(&window_body).contains(approval_secret.as_str()));
    assert_eq!(windows["error_code"], json!("approval_required"));
    assert_eq!(windows["error"], json!(APPROVAL_ERROR));
    assert_eq!(wrong["error_code"], json!("approval_required"));
    assert_eq!(
        runtime_as_approval["error_code"],
        json!("approval_required")
    );
    assert_eq!(short["error_code"], json!("approval_required"));
    assert_eq!(short["error"], json!(APPROVAL_ERROR));
    assert!(!String::from_utf8_lossy(&short_body).contains("short-token"));
    assert!(!String::from_utf8_lossy(&short_body).contains(approval_secret.as_str()));

    // Assert: the approval secret admits the non-exempt tools and is never echoed.
    assert_ne!(admitted["error_code"], json!("approval_required"));
    assert!(admitted.get("value").is_some());
    assert!(!String::from_utf8_lossy(&admitted_body).contains(approval_secret.as_str()));
    assert_ne!(admitted_windows["error_code"], json!("approval_required"));
    assert!(admitted_windows.get("value").is_some());
    Ok(())
}
