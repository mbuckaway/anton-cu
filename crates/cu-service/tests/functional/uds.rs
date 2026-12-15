// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the three system-state subscription tools over UDS.

use std::io;
use std::os::unix::net::UnixStream;

use serde_json::{Value, json};

use crate::support::{Service, hello_request, merged, read_value, send_value};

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
    let (mut stream, session_id, _context) = hello(&service, None)?;

    // Act
    let first = invoke(
        &mut stream,
        &session_id,
        "sub-1",
        "req-sub-1",
        "subscribe_system_state",
        json!({}),
    )?;
    let repeat = invoke(
        &mut stream,
        &session_id,
        "sub-2",
        "req-sub-2",
        "subscribe_system_state",
        json!({}),
    )?;
    let invalid = invoke(
        &mut stream,
        &session_id,
        "sub-3",
        "req-sub-3",
        "subscribe_system_state",
        json!({"pid": "not-an-integer"}),
    )?;
    let missing_target = invoke(
        &mut stream,
        &session_id,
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
    let (mut stream, session_id, context) = hello(&service, None)?;
    let subscribed = invoke(
        &mut stream,
        &session_id,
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
        "get-1",
        "req-get-1",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let foreign_connection = invoke(
        &mut other_stream,
        &other_session,
        "get-2",
        "req-get-2",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let unknown_uuid = invoke(
        &mut stream,
        &session_id,
        "get-3",
        "req-get-3",
        "get_system_state",
        json!({"subscription_id": "00000000-0000-4000-8000-000000000000"}),
    )?;
    let missing_arg = invoke(
        &mut stream,
        &session_id,
        "get-4",
        "req-get-4",
        "get_system_state",
        json!({}),
    )?;
    let still_owned = invoke(
        &mut stream,
        &session_id,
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
    let (mut stream, session_id, context) = hello(&service, None)?;
    let subscribed = invoke(
        &mut stream,
        &session_id,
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
        "unsub-1",
        "req-unsub-1",
        "unsubscribe_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let get_after = invoke(
        &mut stream,
        &session_id,
        "unsub-2",
        "req-unsub-2",
        "get_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let foreign = invoke(
        &mut other_stream,
        &other_session,
        "unsub-3",
        "req-unsub-3",
        "unsubscribe_system_state",
        json!({"subscription_id": subscription_id}),
    )?;
    let missing = invoke(
        &mut stream,
        &session_id,
        "unsub-4",
        "req-unsub-4",
        "unsubscribe_system_state",
        json!({}),
    )?;

    let second_sub = invoke(
        &mut stream,
        &session_id,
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
        "unsub-5",
        "req-unsub-5",
        "unsubscribe_system_state",
        json!({"subscription_id": second_id}),
    )?;
    let still_owned = invoke(
        &mut stream,
        &session_id,
        "unsub-6",
        "req-unsub-6",
        "get_system_state",
        json!({"subscription_id": second_id}),
    )?;
    let owned_stop = invoke(
        &mut stream,
        &session_id,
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
