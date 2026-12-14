// SPDX-License-Identifier: LicenseRef-Proprietary

//! `uds09`: the four `hello` gates, the gate order and the pre-auth rules.
//!
//! The protocol, version and token gates share the single refusal that
//! `fixtures/kimicu-0.7.10/uds/hello-token-compare.json` captured. `PARITY.md`
//! and the epic sheet run `uds09_hello_gate` with `-P functional`.

use serde_json::{Value, json};

use crate::support::{Service, hello_request, is_closed, merged, read_value, send_value};

fn hello_failure(
    service: &Service,
    extra: Value,
) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let token = service.token()?;
    let mut stream = service.connect()?;
    send_value(&mut stream, &merged(hello_request("gate", &token), extra))?;
    let reply = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);
    Ok((reply, closed))
}

fn without(value: Value, key: &str) -> Value {
    let mut value = value;
    if let Some(object) = value.as_object_mut() {
        object.remove(key);
    }
    value
}

#[test]
fn uds09_hello_gate() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;

    // Act
    let (protocol, protocol_closed) = hello_failure(&service, json!({"protocol": "KimiCU-UDS-1"}))?;
    let (version, version_closed) = hello_failure(&service, json!({"versions": [2]}))?;
    let (token, token_closed) = hello_failure(&service, json!({"token": "not-the-token"}))?;
    let (all, all_closed) = hello_failure(
        &service,
        json!({
            "protocol": "KimiCU-UDS-1",
            "versions": [2],
            "token": "not-the-token",
        }),
    )?;
    let (version_before_uuid, version_before_uuid_closed) = hello_failure(
        &service,
        json!({"versions": [2], "recording_task_id": "not-a-uuid"}),
    )?;
    let (token_before_uuid, token_before_uuid_closed) = hello_failure(
        &service,
        json!({"token": "not-the-token", "observation_context": "not-a-uuid"}),
    )?;
    let (observation, observation_closed) = hello_failure(
        &service,
        json!({
            "observation_context": "not-a-uuid",
            "recording_task_id": "not-a-uuid",
        }),
    )?;

    // Assert
    assert_eq!(protocol["error_code"], json!("unauthorized"));
    assert_eq!(
        protocol["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(protocol_closed, "the protocol gate closes the connection");
    assert_eq!(version["error_code"], json!("unauthorized"));
    assert_eq!(
        version["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(version_closed, "the version gate closes the connection");
    assert_eq!(token["error_code"], json!("unauthorized"));
    assert_eq!(
        token["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(token_closed, "the token gate closes the connection");
    assert_eq!(all["error_code"], json!("unauthorized"));
    assert_eq!(
        all["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(all_closed, "the first gate closes the connection");
    assert_eq!(version_before_uuid["error_code"], json!("unauthorized"));
    assert_eq!(
        version_before_uuid["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(
        version_before_uuid_closed,
        "the version gate precedes the UUID gates and closes the connection"
    );
    assert_eq!(token_before_uuid["error_code"], json!("unauthorized"));
    assert_eq!(
        token_before_uuid["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(
        token_before_uuid_closed,
        "the token gate precedes the UUID gates and closes the connection"
    );
    assert_eq!(observation["error_code"], json!("invalid_request"));
    assert_eq!(
        observation["error"],
        json!("observation_context must be a UUID")
    );
    assert!(
        observation_closed,
        "the observation gate precedes the recording gate and closes the connection"
    );
    Ok(())
}

#[test]
fn test_uds09_missing_token_returns_the_oracle_refusal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let body = without(hello_request("gate", &token), "token");

    // Act
    send_value(&mut stream, &body)?;
    let reply = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "the token gate closes the connection");
    Ok(())
}

#[test]
fn test_uds09_hello_twice_returns_invalid_request_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = hello_request("first", &token);

    // Act
    send_value(&mut stream, &request)?;
    let first = read_value(&mut stream)?;
    send_value(&mut stream, &hello_request("second", &token))?;
    let second = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);

    // Assert
    assert_eq!(first["ok"], json!(true));
    assert_eq!(second["error_code"], json!("invalid_request"));
    assert_eq!(second["error"], json!("hello is accepted only once"));
    assert!(closed, "a second hello closes the connection");
    Ok(())
}

#[test]
fn test_uds09_pre_auth_invoke_returns_unauthorized_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let mut stream = service.connect()?;
    let request = json!({
        "type": "invoke",
        "id": 1,
        "request_id": "req-1",
        "session_id": "unknown",
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 1000,
    });

    // Act
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!("hello required"));
    assert!(closed, "a pre-auth non-hello closes the connection");
    Ok(())
}

#[test]
fn test_uds09_unknown_type_returns_invalid_request_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let mut stream = service.connect()?;

    // Act
    send_value(&mut stream, &json!({"type": "bogus", "id": 2}))?;
    let reply = read_value(&mut stream)?;
    let closed = is_closed(&mut stream);

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert!(closed, "an unknown type closes the connection");
    Ok(())
}
