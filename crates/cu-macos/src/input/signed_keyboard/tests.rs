// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the optional signed-keyboard delivery path.

use std::cell::RefCell;

use super::{
    SIGNED_KEYBOARD_ENV, SignedKeyboardError, SignedKeyboardRequest, SignedKeyboardRoles,
    try_signed_post,
};

#[test]
fn test_signed_keyboard_env_name_uses_the_anton_cu_prefix() {
    // Act
    let name = SIGNED_KEYBOARD_ENV;

    // Assert
    assert_eq!(name, "ANTON_CU_SIGNED_KEYBOARD");
}

#[test]
fn test_signed_keyboard_disabled_value_returns_disabled() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: Some("0"),
        pid: 42,
    };
    let roles = SignedKeyboardRoles::<fn(&u32, i32) -> Option<u8>, fn(&mut u32, u8), fn(i32, &u32)> {
        signer: None,
        setter: None,
        poster: None,
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Err(SignedKeyboardError::Disabled));
}

#[test]
fn test_signed_keyboard_missing_signer_returns_missing_signer() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: None,
        pid: 42,
    };
    let roles = SignedKeyboardRoles::<fn(&u32, i32) -> Option<u8>, fn(&mut u32, u8), fn(i32, &u32)> {
        signer: None,
        setter: Some(|_, _| {}),
        poster: Some(|_, _| {}),
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Err(SignedKeyboardError::MissingSigner));
}

#[test]
fn test_signed_keyboard_missing_setter_returns_missing_setter() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: Some("1"),
        pid: 42,
    };
    let roles = SignedKeyboardRoles::<_, fn(&mut u32, u8), fn(i32, &u32)> {
        signer: Some(|_: &u32, _: i32| Some(7)),
        setter: None,
        poster: Some(|_: i32, _: &u32| {}),
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Err(SignedKeyboardError::MissingSetter));
}

#[test]
fn test_signed_keyboard_missing_poster_returns_missing_poster() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: Some("1"),
        pid: 42,
    };
    let roles = SignedKeyboardRoles::<_, fn(&mut u32, u8), fn(i32, &u32)> {
        signer: Some(|_: &u32, _: i32| Some(7)),
        setter: Some(|_: &mut u32, _: u8| {}),
        poster: None,
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Err(SignedKeyboardError::MissingPoster));
}

#[test]
fn test_signed_keyboard_signer_refusal_returns_sign_failed() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: None,
        pid: 42,
    };
    let roles = SignedKeyboardRoles::<_, fn(&mut u32, u8), fn(i32, &u32)> {
        signer: Some(|_: &u32, _: i32| None),
        setter: Some(|_: &mut u32, _: u8| {}),
        poster: Some(|_: i32, _: &u32| {}),
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Err(SignedKeyboardError::SignFailed));
}

#[test]
fn test_signed_keyboard_runs_sign_then_setter_then_poster_in_order() {
    // Arrange
    let request = SignedKeyboardRequest {
        environment: Some("1"),
        pid: 42,
    };
    let calls: RefCell<Vec<(&str, i64)>> = RefCell::new(Vec::new());
    let roles = SignedKeyboardRoles {
        signer: Some(|_event: &u32, pid: i32| {
            calls.borrow_mut().push(("sign", i64::from(pid)));
            Some(7_u8)
        }),
        setter: Some(|event: &mut u32, signed: u8| {
            calls.borrow_mut().push(("set", i64::from(signed)));
            *event = 9;
        }),
        poster: Some(|pid: i32, event: &u32| {
            calls.borrow_mut().push(("post", i64::from(pid)));
            calls.borrow_mut().push(("event", i64::from(*event)));
        }),
    };
    let mut event = 0_u32;

    // Act
    let result = try_signed_post(request, roles, &mut event);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        calls.into_inner(),
        vec![("sign", 42), ("set", 7), ("post", 42), ("event", 9),]
    );
}

#[test]
fn test_signed_keyboard_roles_debug_reports_the_type() {
    // Arrange
    let roles = SignedKeyboardRoles::<u8, u8, u8> {
        signer: Some(1),
        setter: None,
        poster: Some(3),
    };

    // Act
    let debug = format!("{roles:?}");

    // Assert
    assert!(debug.contains("SignedKeyboardRoles"));
}

#[test]
fn test_signed_keyboard_error_display_returns_each_message() {
    // Act
    let messages = (
        SignedKeyboardError::Disabled.to_string(),
        SignedKeyboardError::MissingSigner.to_string(),
        SignedKeyboardError::MissingSetter.to_string(),
        SignedKeyboardError::MissingPoster.to_string(),
        SignedKeyboardError::SignFailed.to_string(),
    );

    // Assert
    assert_eq!(
        messages,
        (
            "signed keyboard disabled".to_owned(),
            "missing signed-keyboard signer symbol".to_owned(),
            "missing signed-keyboard setter symbol".to_owned(),
            "missing signed-keyboard poster symbol".to_owned(),
            "signed-keyboard signer rejected the event".to_owned(),
        )
    );
}

fn run_signed_post(
    environment: Option<&str>,
    signer_present: bool,
    setter_present: bool,
    poster_present: bool,
    sign_ok: bool,
) -> Result<(), SignedKeyboardError> {
    let request = SignedKeyboardRequest {
        environment,
        pid: 42,
    };
    let signer = |_event: &u32, _pid: i32| sign_ok.then_some(7_u8);
    let setter = |_event: &mut u32, _signed: u8| {};
    let poster = |_pid: i32, _event: &u32| {};
    let roles = SignedKeyboardRoles {
        signer: signer_present.then_some(signer),
        setter: setter_present.then_some(setter),
        poster: poster_present.then_some(poster),
    };
    let mut event = 0_u32;
    try_signed_post(request, roles, &mut event)
}

#[test]
fn test_signed_keyboard_reused_roles_cover_every_degradation() {
    // Act
    let disabled = run_signed_post(Some("0"), true, true, true, true);
    let missing_signer = run_signed_post(None, false, true, true, true);
    let missing_setter = run_signed_post(None, true, false, true, true);
    let missing_poster = run_signed_post(None, true, true, false, true);
    let sign_failed = run_signed_post(Some("1"), true, true, true, false);
    let delivered = run_signed_post(Some("1"), true, true, true, true);

    // Assert
    assert_eq!(disabled, Err(SignedKeyboardError::Disabled));
    assert_eq!(missing_signer, Err(SignedKeyboardError::MissingSigner));
    assert_eq!(missing_setter, Err(SignedKeyboardError::MissingSetter));
    assert_eq!(missing_poster, Err(SignedKeyboardError::MissingPoster));
    assert_eq!(sign_failed, Err(SignedKeyboardError::SignFailed));
    assert_eq!(delivered, Ok(()));
}
