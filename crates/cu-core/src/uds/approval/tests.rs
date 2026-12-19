// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the approval gate, the exempt set and the approval secret.

use super::{
    APPROVAL_SECRET_LEN, ApprovalPolicy, ApprovalSecret, ApprovalSecretError, EXEMPT_TOOLS, check,
    is_exempt, provided_matches,
};
use crate::uds::dispatch::{ERROR_APPROVAL, ProtocolError};

const SECRET_TEXT: &str = "fedcba98-7654-3210-fedc-ba9876543210";
const WRONG_SAME_LENGTH: &str = "fedcba98-7654-3210-fedc-ba9876543211";

fn secret() -> Result<ApprovalSecret, ApprovalSecretError> {
    ApprovalSecret::parse(SECRET_TEXT.as_bytes())
}

fn fixture() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/approval-policy.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn assert_active_method_policy(secret_bytes: &[u8]) {
    for method in crate::tools::registry::active_methods() {
        let result = check(method, true, None, secret_bytes);
        if *method == "list_apps" || *method == "get_app_state" {
            assert_eq!(result, Ok(()), "exempt method {method}");
        } else {
            assert_eq!(
                result,
                Err(ProtocolError::approval_required(ERROR_APPROVAL)),
                "non-exempt method {method}"
            );
        }
    }
}

#[test]
fn test_approval_exempt_set_matches_the_u09_fixture() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = fixture()?;
    let items = fixture["observed"]["approval_exempt_tools"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("approval_exempt_tools"))?;
    let names: Vec<&str> = items.iter().filter_map(serde_json::Value::as_str).collect();

    // Act / Assert
    assert_eq!(
        fixture["observed"]["requires_approval_token"],
        serde_json::json!(false)
    );
    assert_eq!(names, EXEMPT_TOOLS.to_vec());
    assert_eq!(
        fixture["static"]["get_window_state_exemption"],
        serde_json::json!("unrecovered (U-09)")
    );
    Ok(())
}

#[test]
fn test_approval_policy_default_requires_the_token() {
    // Act
    let default = ApprovalPolicy::default();
    let disabled = ApprovalPolicy::new(false);

    // Assert
    assert!(default.requires_approval_token());
    assert!(!disabled.requires_approval_token());
}

#[test]
fn test_approval_is_exempt_covers_only_list_apps_and_get_app_state() {
    // Act / Assert
    assert!(is_exempt("list_apps"));
    assert!(is_exempt("get_app_state"));
    assert!(!is_exempt("get_window_state"));
    assert!(!is_exempt("list_windows"));
}

#[test]
fn test_approval_exempt_list_apps_returns_ok_without_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("list_apps", true, None, secret.as_bytes());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_exempt_get_app_state_returns_ok_without_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("get_app_state", true, None, secret.as_bytes());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_exempt_method_ignores_a_wrong_provided_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("list_apps", true, Some(b"wrong"), secret.as_bytes());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_get_window_state_without_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("get_window_state", true, None, secret.as_bytes());

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    assert_eq!(ERROR_APPROVAL.len(), 36);
    Ok(())
}

#[test]
fn test_approval_list_windows_without_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("list_windows", true, None, secret.as_bytes());

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    Ok(())
}

#[test]
fn test_approval_disabled_policy_allows_non_exempt_without_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("get_window_state", false, None, secret.as_bytes());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_disabled_policy_ignores_a_wrong_provided_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("list_apps", false, Some(b"wrong"), secret.as_bytes());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_matching_token_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check(
        "get_window_state",
        true,
        Some(SECRET_TEXT.as_bytes()),
        secret.as_bytes(),
    );

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_approval_same_length_wrong_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let result = check(
        "get_window_state",
        true,
        Some(WRONG_SAME_LENGTH.as_bytes()),
        secret.as_bytes(),
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    Ok(())
}

#[test]
fn test_approval_same_length_wrong_token_visits_every_byte()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;
    let mut visited = Vec::new();

    // Act
    let matches = provided_matches(
        Some(WRONG_SAME_LENGTH.as_bytes()),
        secret.as_bytes(),
        &mut |index| visited.push(index),
    );

    // Assert
    assert!(!matches);
    assert_eq!(visited, (0..APPROVAL_SECRET_LEN).collect::<Vec<_>>());
    Ok(())
}

#[test]
fn test_approval_short_token_returns_approval_required() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;
    let short = &SECRET_TEXT.as_bytes()[..APPROVAL_SECRET_LEN - 1];

    // Act
    let result = check("get_window_state", true, Some(short), secret.as_bytes());

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    Ok(())
}

#[test]
fn test_approval_long_token_returns_approval_required() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;
    let long = format!("{SECRET_TEXT}x");

    // Act
    let result = check(
        "get_window_state",
        true,
        Some(long.as_bytes()),
        secret.as_bytes(),
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    Ok(())
}

#[test]
fn test_approval_wrong_length_token_fails_without_visiting_any_byte()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;
    let short = &SECRET_TEXT.as_bytes()[..APPROVAL_SECRET_LEN - 1];
    let mut visited = Vec::new();

    // Act
    let matches = provided_matches(Some(short), secret.as_bytes(), &mut |index| {
        visited.push(index)
    });

    // Assert
    assert!(!matches);
    assert!(visited.is_empty());
    Ok(())
}

#[test]
fn test_approval_missing_token_returns_approval_required() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let secret = secret()?;

    // Act
    let result = check("get_window_state", true, None, secret.as_bytes());

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    Ok(())
}

#[test]
fn test_approval_error_never_contains_the_secret_or_provided_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let error = check(
        "get_window_state",
        true,
        Some(WRONG_SAME_LENGTH.as_bytes()),
        secret.as_bytes(),
    )
    .err()
    .ok_or_else(|| std::io::Error::other("expected an approval refusal"))?;
    let message = error.message().to_owned();
    let display = error.to_string();
    let secret_debug = format!("{secret:?}");

    // Assert
    assert_eq!(message, ERROR_APPROVAL);
    assert!(!message.contains(SECRET_TEXT));
    assert!(!message.contains(WRONG_SAME_LENGTH));
    assert!(!display.contains(SECRET_TEXT));
    assert!(!display.contains(WRONG_SAME_LENGTH));
    assert!(!secret_debug.contains(SECRET_TEXT));
    Ok(())
}

#[test]
fn test_approval_every_active_method_follows_the_exempt_set()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act / Assert
    assert_active_method_policy(secret.as_bytes());
    Ok(())
}

#[test]
fn test_approval_secret_new_is_a_36_byte_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let secret = ApprovalSecret::new();
    let text = String::from_utf8(secret.as_bytes().to_vec())?;

    // Assert
    assert_eq!(secret.as_bytes().len(), APPROVAL_SECRET_LEN);
    assert!(crate::uds::is_uuid(&text));
    Ok(())
}

#[test]
fn test_approval_secret_parse_accepts_a_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let secret = secret()?;

    // Assert
    assert_eq!(secret.as_bytes().as_slice(), SECRET_TEXT.as_bytes());
    Ok(())
}

#[test]
fn test_approval_secret_from_bytes_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let bytes: [u8; APPROVAL_SECRET_LEN] = SECRET_TEXT.as_bytes().try_into()?;

    // Act
    let secret = ApprovalSecret::from_bytes(bytes);

    // Assert
    assert_eq!(secret.as_bytes(), &bytes);
    Ok(())
}

#[test]
fn test_approval_secret_parse_empty_returns_short() {
    // Act
    let result = ApprovalSecret::parse(&[]);

    // Assert
    assert_eq!(result.err(), Some(ApprovalSecretError::Short { found: 0 }));
}

#[test]
fn test_approval_secret_parse_short_returns_short() {
    // Arrange
    let short = &SECRET_TEXT.as_bytes()[..APPROVAL_SECRET_LEN - 1];

    // Act
    let result = ApprovalSecret::parse(short);

    // Assert
    assert_eq!(
        result.err(),
        Some(ApprovalSecretError::Short {
            found: APPROVAL_SECRET_LEN - 1
        })
    );
}

#[test]
fn test_approval_secret_parse_trailing_returns_trailing_data()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let long = format!("{SECRET_TEXT}x");

    // Act
    let result = ApprovalSecret::parse(long.as_bytes());

    // Assert
    assert_eq!(
        result.err(),
        Some(ApprovalSecretError::TrailingData {
            found: APPROVAL_SECRET_LEN + 1
        })
    );
    Ok(())
}

#[test]
fn test_approval_secret_parse_non_uuid_returns_not_uuid() {
    // Arrange
    let malformed = [b'z'; APPROVAL_SECRET_LEN];

    // Act
    let result = ApprovalSecret::parse(&malformed);

    // Assert
    assert_eq!(result.err(), Some(ApprovalSecretError::NotUuid));
}

#[test]
fn test_approval_secret_debug_redacts_the_bytes() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let secret = secret()?;

    // Act
    let debug = format!("{secret:?}");

    // Assert
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains(SECRET_TEXT));
    Ok(())
}

#[test]
fn test_approval_secret_default_is_a_36_byte_secret() {
    // Act
    let secret = ApprovalSecret::default();

    // Assert
    assert_eq!(secret.as_bytes().len(), APPROVAL_SECRET_LEN);
}

#[test]
fn test_approval_secret_error_display_returns_each_message() {
    // Arrange
    let short = ApprovalSecretError::Short { found: 35 };
    let trailing = ApprovalSecretError::TrailingData { found: 37 };
    let not_uuid = ApprovalSecretError::NotUuid;

    // Act
    let short_message = short.to_string();
    let trailing_message = trailing.to_string();
    let not_uuid_message = not_uuid.to_string();

    // Assert
    assert_eq!(
        short_message,
        "the approval secret holds 35 bytes, fewer than the 36-byte UUID"
    );
    assert_eq!(
        trailing_message,
        "the approval secret holds 37 bytes; trailing data after the 36-byte UUID"
    );
    assert_eq!(
        not_uuid_message,
        "the approval secret is not a UUID in 8-4-4-4-12 form"
    );
}
