// SPDX-License-Identifier: LicenseRef-Proprietary

//! `uds12`: the hello reply, the 21 methods and the 14 capabilities.

use serde_json::{Map, Value, json};

use crate::support::{Service, artifact, hello_request, merged, read_value, send_value};

const OBSERVATION_TEXT: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";

#[test]
fn uds12_hello_reply_and_capabilities() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let artifact = artifact()?;
    let mut stream = service.connect()?;
    let request = merged(
        hello_request("hello-uds12", &token),
        json!({"observation_context": OBSERVATION_TEXT}),
    );

    // Act
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["id"], json!("hello-uds12"));
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(reply["version"], json!(1));
    assert_eq!(reply["runtime_version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(reply["observation_context"], json!(OBSERVATION_TEXT));
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no session_id"))?;
    assert_eq!(session_id.len(), 36);
    assert!(cu_core::uds::is_uuid(session_id), "session_id is a UUID");
    assert_eq!(reply["methods"], artifact["methodsInEnumOrder"]);
    assert_eq!(reply["methods"].as_array().map(Vec::len), Some(21));
    assert_eq!(reply["capabilities"].as_object().map(Map::len), Some(14));
    assert_eq!(reply["capabilities"]["state_diff"], json!(true));
    assert_eq!(reply["capabilities"]["attachments"], json!(true));
    assert_eq!(reply["capabilities"]["moves_real_pointer"], json!(false));
    assert_eq!(reply["capabilities"]["observation_contexts"], json!(true));
    assert_eq!(reply["capabilities"]["snapshot_binding"], json!(true));
    assert_eq!(
        reply["capabilities"]["foreground_fallback_supported"],
        json!(true)
    );
    assert_eq!(reply["capabilities"]["supports_cancellation"], json!(true));
    assert_eq!(
        reply["capabilities"]["requires_approval_token"],
        json!(false)
    );
    assert_eq!(
        reply["capabilities"]["supports_audio_recording"],
        json!(false)
    );
    assert_eq!(
        reply["capabilities"]["supports_window_objects"],
        json!(true)
    );
    assert_eq!(reply["capabilities"]["supports_app_policy"], json!(false));
    assert_eq!(
        reply["capabilities"]["supports_plain_text_paste"],
        json!(true)
    );
    assert_eq!(reply["capabilities"]["supports_rich_paste"], json!(true));
    assert_eq!(reply["capabilities"]["context_menu_handoff"], json!(true));
    Ok(())
}

#[test]
fn test_uds12_hello_mints_observation_context_when_absent() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;

    // Act
    send_value(&mut stream, &hello_request("hello-minted", &token))?;
    let reply = read_value(&mut stream)?;

    // Assert
    let context = reply["observation_context"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no observation_context"))?;
    assert_eq!(context.len(), 36);
    assert!(cu_core::uds::is_uuid(context), "the context is a UUID");
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no session_id"))?;
    assert_ne!(session_id, context, "the session id and context differ");
    Ok(())
}

#[test]
fn test_uds12_hello_echoes_a_numeric_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = merged(hello_request("ignored", &token), json!({"id": 12}));
    let numeric: Value = serde_json::from_str("12")?;

    // Act
    send_value(&mut stream, &request)?;
    let reply: Value = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["id"], numeric);
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}
