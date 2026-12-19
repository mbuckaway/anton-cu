// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the menu-owner registry and the `finish_cell` gate.

use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{
    ERROR_FINISH_CELL, ERROR_FINISH_CELL_LEN, ERROR_OWNER_UNAVAILABLE, MenuOwners, MenuToken,
    PRESERVE_CONTEXT_MENU_KEY, SharedMenuOwners, TOKEN_LEN, UUID_TEXT_LEN, finish_cell,
};
use crate::uds::diagnostics::REASON_CANCELLED;
use crate::uds::dispatch::ProtocolError;
use crate::uds::invoke::Session;

const OBSERVATION: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";
const OTHER_OBSERVATION: &str = "AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE";
const RECORDING: &str = "0F0E0D0C-0B0A-4908-8706-050403020100";
const OTHER_RECORDING: &str = "11111111-2222-4333-8444-555555555555";
const VALID_TOKEN: &str =
    "8421F7FB-16EA-4E68-81F9-ED13EFBE45A10F0E0D0C-0B0A-4908-8706-050403020100";
const MANY_OWNERS: usize = 300;

fn valid_token() -> MenuToken {
    MenuToken::parse(VALID_TOKEN).unwrap_or_else(MenuToken::mint)
}

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn register_many(owners: &mut MenuOwners, count: usize) -> Vec<MenuToken> {
    let mut tokens = Vec::with_capacity(count);
    for index in 0..count {
        let recording = format!("00000000-0000-4000-8000-{index:012}");
        tokens.push(owners.register(OBSERVATION, Some(&recording)));
    }
    tokens
}

fn borrowed_session(owners: &mut MenuOwners) -> Session {
    let token = owners.register(OBSERVATION, Some(RECORDING));
    let mut session = Session::new();
    session.authenticate("session-menu".to_owned());
    session.set_recording_task_id(Some(RECORDING.to_owned()));
    session.set_borrowed_menu_owner(token.as_str().to_owned());
    session
}

fn refused_finish_cell() -> ProtocolError {
    ProtocolError::invalid_request(ERROR_FINISH_CELL)
}

#[test]
fn test_menu_token_mint_has_72_uppercase_uuid_characters() {
    // Act
    let token = MenuToken::mint();

    // Assert
    assert_eq!(token.as_str().len(), TOKEN_LEN);
    assert_eq!(TOKEN_LEN, 72);
    assert_eq!(UUID_TEXT_LEN, 36);
    assert!(
        token
            .as_str()
            .bytes()
            .all(|byte| { byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte) || byte == b'-' })
    );
    assert_eq!(
        token.as_str().chars().filter(|c| *c == '-').count(),
        8,
        "two hyphenated UUIDs carry eight hyphens"
    );
}

#[test]
fn test_menu_token_mint_halves_are_uppercase_uuid_strings() {
    // Act
    let token = MenuToken::mint();
    let first = token.as_str().get(..UUID_TEXT_LEN).unwrap_or_default();
    let second = token.as_str().get(UUID_TEXT_LEN..).unwrap_or_default();

    // Assert
    assert!(uuid::Uuid::parse_str(first).is_ok());
    assert!(uuid::Uuid::parse_str(second).is_ok());
    assert_eq!(
        uuid::Uuid::parse_str(first)
            .ok()
            .map(|parsed| parsed.hyphenated().to_string().to_ascii_uppercase())
            .as_deref(),
        Some(first)
    );
    assert_eq!(
        uuid::Uuid::parse_str(second)
            .ok()
            .map(|parsed| parsed.hyphenated().to_string().to_ascii_uppercase())
            .as_deref(),
        Some(second)
    );
}

#[test]
fn test_menu_token_parse_accepts_two_uppercase_uuids() {
    // Act
    let parsed = MenuToken::parse(VALID_TOKEN);

    // Assert
    assert_eq!(parsed.as_ref().map(MenuToken::as_str), Some(VALID_TOKEN));
}

#[test]
fn test_menu_token_parse_rejects_wrong_length() {
    // Arrange
    let short = VALID_TOKEN.get(..TOKEN_LEN - 1).unwrap_or_default();

    // Act
    let parsed = MenuToken::parse(short);

    // Assert
    assert_eq!(parsed, None);
}

#[test]
fn test_menu_token_parse_rejects_lowercase_hex() {
    // Arrange
    let lower = VALID_TOKEN.to_ascii_lowercase();

    // Act
    let parsed = MenuToken::parse(&lower);

    // Assert
    assert_eq!(parsed, None);
}

#[test]
fn test_menu_token_parse_rejects_missing_hyphen() {
    // Arrange
    let missing = VALID_TOKEN.replacen('-', "A", 1);

    // Act
    let parsed = MenuToken::parse(&missing);

    // Assert
    assert_eq!(parsed, None);
}

#[test]
fn test_menu_token_parse_rejects_hyphen_in_hex_position() {
    // Arrange
    let displaced = format!("-{}", VALID_TOKEN.get(1..).unwrap_or_default());

    // Act
    let parsed = MenuToken::parse(&displaced);

    // Assert
    assert_eq!(parsed, None);
}

#[test]
fn test_menu_token_parse_rejects_non_hex_character() {
    // Arrange
    let non_hex = format!("G{}", VALID_TOKEN.get(1..).unwrap_or_default());

    // Act
    let parsed = MenuToken::parse(&non_hex);

    // Assert
    assert_eq!(parsed, None);
}

#[test]
fn test_menu_owners_new_is_empty() {
    // Act
    let owners = MenuOwners::new();

    // Assert
    assert_eq!(owners.len(), 0);
    assert!(owners.is_empty());
}

#[test]
fn test_menu_owners_register_inserts_an_entry() {
    // Arrange
    let mut owners = MenuOwners::new();

    // Act
    let token = owners.register(OBSERVATION, Some(RECORDING));

    // Assert
    assert_eq!(owners.len(), 1);
    assert!(owners.contains(token.as_str()));
    let entry = owners.resolve(&token, OBSERVATION, Some(RECORDING));
    assert_eq!(
        (
            entry.map(|entry| entry.observation_context()),
            entry.and_then(|entry| entry.recording_task_id())
        ),
        (Some(OBSERVATION), Some(RECORDING))
    );
}

#[test]
fn test_menu_owners_register_accepts_absent_recording_task() {
    // Arrange
    let mut owners = MenuOwners::new();

    // Act
    let token = owners.register(OBSERVATION, None);

    // Assert
    assert!(owners.resolve(&token, OBSERVATION, None).is_some());
}

#[test]
fn test_menu_owners_resolve_unknown_token_returns_none() {
    // Arrange
    let owners = MenuOwners::new();
    let token = valid_token();

    // Act
    let entry = owners.resolve(&token, OBSERVATION, Some(RECORDING));

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_menu_owners_resolve_wrong_observation_context_returns_none() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    let entry = owners.resolve(&token, OTHER_OBSERVATION, Some(RECORDING));

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_menu_owners_resolve_wrong_recording_task_returns_none() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    let entry = owners.resolve(&token, OBSERVATION, Some(OTHER_RECORDING));

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_menu_owners_resolve_some_recording_with_none_probe_returns_none() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    let entry = owners.resolve(&token, OBSERVATION, None);

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_menu_owners_resolve_none_recording_with_some_probe_returns_none() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, None);

    // Act
    let entry = owners.resolve(&token, OBSERVATION, Some(RECORDING));

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_menu_owners_remove_owned_removes_the_token() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    owners.remove_owned(token.as_str());

    // Assert
    assert_eq!(owners.len(), 0);
    assert!(!owners.contains(token.as_str()));
    assert!(owners.is_empty());
}

#[test]
fn test_menu_owners_remove_owned_unknown_token_is_a_no_op() {
    // Arrange
    let mut owners = MenuOwners::new();
    let kept = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    owners.remove_owned("not-a-registered-token");

    // Assert
    assert_eq!(owners.len(), 1);
    assert!(owners.contains(kept.as_str()));
}

#[test]
fn test_menu_owners_register_has_no_capacity_limit() {
    // Arrange
    let mut owners = MenuOwners::new();

    // Act
    let tokens = register_many(&mut owners, MANY_OWNERS);

    // Assert
    assert_eq!(owners.len(), MANY_OWNERS);
    let first = tokens.first().map(|token| owners.contains(token.as_str()));
    let last = tokens.last().map(|token| owners.contains(token.as_str()));
    assert_eq!((first, last), (Some(true), Some(true)));
}

#[test]
fn test_menu_owners_entry_remains_without_a_ttl() {
    // Arrange
    let mut owners = MenuOwners::new();
    let survivor = owners.register(OBSERVATION, Some(RECORDING));

    // Act
    let _many = register_many(&mut owners, MANY_OWNERS);

    // Assert
    assert!(
        owners
            .resolve(&survivor, OBSERVATION, Some(RECORDING))
            .is_some()
    );
}

#[test]
fn test_menu_owners_release_owned_removes_owned_token_and_clears_session() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));
    let mut session = Session::new();
    session.set_owned_menu_owner(token.as_str().to_owned());

    // Act
    owners.release_owned(&mut session);

    // Assert
    assert!(!owners.contains(token.as_str()));
    assert_eq!(session.owned_menu_owner(), None);
}

#[test]
fn test_menu_owners_release_owned_keeps_a_borrowed_owner() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));
    let mut session = Session::new();
    session.set_borrowed_menu_owner(token.as_str().to_owned());

    // Act
    owners.release_owned(&mut session);

    // Assert
    assert!(owners.contains(token.as_str()));
    assert_eq!(session.borrowed_menu_owner(), Some(token.as_str()));
}

#[test]
fn test_menu_owners_release_owned_without_a_token_is_a_no_op() {
    // Arrange
    let mut owners = MenuOwners::new();
    let kept = owners.register(OBSERVATION, Some(RECORDING));
    let mut session = Session::new();

    // Act
    owners.release_owned(&mut session);

    // Assert
    assert!(owners.contains(kept.as_str()));
}

#[test]
fn test_shared_menu_owners_shares_the_registry() {
    // Arrange
    let shared = SharedMenuOwners::new();
    let clone = shared.clone();

    // Act
    let token = clone.register(OBSERVATION, Some(RECORDING));

    // Assert
    assert!(shared.resolve(&token, OBSERVATION, Some(RECORDING)));
    assert_eq!(shared.len(), 1);
    assert!(!shared.is_empty());
}

#[test]
fn test_shared_menu_owners_remove_owned_removes_the_token() {
    // Arrange
    let shared = SharedMenuOwners::new();
    let token = shared.register(OBSERVATION, Some(RECORDING));

    // Act
    shared.remove_owned(token.as_str());

    // Assert
    assert!(!shared.resolve(&token, OBSERVATION, Some(RECORDING)));
    assert!(shared.is_empty());
}

#[test]
fn test_menu_finish_cell_constants_are_exact() {
    // Assert
    assert_eq!(ERROR_FINISH_CELL.len(), ERROR_FINISH_CELL_LEN);
    assert_eq!(ERROR_FINISH_CELL_LEN, 64);
    assert_eq!(
        ERROR_FINISH_CELL,
        "finish_cell requires a live menu owner and no in-flight requests"
    );
    assert_eq!(ERROR_OWNER_UNAVAILABLE.len(), 75);
    assert_eq!(
        ERROR_OWNER_UNAVAILABLE,
        "context menu owner is unavailable or belongs to another observation context"
    );
    assert_eq!(PRESERVE_CONTEXT_MENU_KEY, "preserve_context_menu");
}

#[test]
fn test_menu_finish_cell_without_menu_owner_returns_the_refusal() {
    // Arrange
    let owners = MenuOwners::new();
    let mut session = Session::new();
    session.authenticate("session-menu".to_owned());

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
}

#[test]
fn test_menu_finish_cell_with_only_owned_owner_returns_the_refusal() {
    // Arrange
    let mut owners = MenuOwners::new();
    let token = owners.register(OBSERVATION, Some(RECORDING));
    let mut session = Session::new();
    session.authenticate("session-menu".to_owned());
    session.set_owned_menu_owner(token.as_str().to_owned());

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
}

#[test]
fn test_menu_finish_cell_with_closed_session_returns_the_refusal() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);
    let _closed = session.pending_mut().close_input_session();

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
}

#[test]
fn test_menu_finish_cell_with_removed_owner_returns_the_refusal() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);
    let token = session
        .borrowed_menu_owner()
        .map(str::to_owned)
        .unwrap_or_default();
    owners.remove_owned(&token);

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
}

#[test]
fn test_menu_finish_cell_with_in_flight_request_returns_the_refusal() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);
    let _reserved = session.reserve("req-inflight");

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
}

#[test]
fn test_menu_finish_cell_with_completed_request_succeeds() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);
    let _reserved = session.reserve("req-completed");
    session.release("req-completed");

    // Act
    let result = finish_cell(
        &owners,
        &mut session,
        &object_of(json!({"preserve_context_menu": true})),
    );

    // Assert
    assert_eq!(result, Ok(true));
}

#[test]
fn test_menu_finish_cell_with_preserve_true_returns_ok_true() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);

    // Act
    let result = finish_cell(
        &owners,
        &mut session,
        &object_of(json!({"preserve_context_menu": true})),
    );

    // Assert
    assert_eq!(result, Ok(true));
    assert!(session.cell_finished());
    assert!(session.preserve_context_menu());
}

#[test]
fn test_menu_finish_cell_with_preserve_false_returns_ok_false() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);

    // Act
    let result = finish_cell(
        &owners,
        &mut session,
        &object_of(json!({"preserve_context_menu": false})),
    );

    // Assert
    assert_eq!(result, Ok(false));
    assert!(session.cell_finished());
    assert!(!session.preserve_context_menu());
}

#[test]
fn test_menu_finish_cell_without_preserve_returns_ok_false() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);

    // Act
    let result = finish_cell(&owners, &mut session, &object_of(json!({})));

    // Assert
    assert_eq!(result, Ok(false));
    assert!(session.cell_finished());
    assert!(!session.preserve_context_menu());
}

#[test]
fn test_menu_finish_cell_with_non_boolean_preserve_returns_the_refusal() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);

    // Act
    let result = finish_cell(
        &owners,
        &mut session,
        &object_of(json!({"preserve_context_menu": "yes"})),
    );

    // Assert
    assert_eq!(result, Err(refused_finish_cell()));
    assert!(!session.cell_finished());
}

#[test]
fn test_menu_finish_cell_after_interruption_returns_ok_false() {
    // Arrange
    let mut owners = MenuOwners::new();
    let mut session = borrowed_session(&mut owners);
    let _reserved = session.reserve("req-interrupted");
    let _interrupted =
        session
            .pending_mut()
            .interrupt("req-interrupted", REASON_CANCELLED, Duration::ZERO);

    // Act
    let result = finish_cell(
        &owners,
        &mut session,
        &object_of(json!({"preserve_context_menu": true})),
    );

    // Assert
    assert_eq!(result, Ok(false));
    assert!(session.cell_finished());
    assert!(session.preserve_context_menu());
}
