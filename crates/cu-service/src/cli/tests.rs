// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the command verb parser.

use std::cell::Cell;
use std::io;

use cu_core::update::UpdateError;
use cu_service::mcp::client::ClientError;

use super::{RunError, Verb, VerbError, parse, run, version_banner, version_requested};
use crate::server::ServerError;

fn unused_mcp() -> Result<(), RunError> {
    Ok(())
}

fn unused_update() -> Result<(), RunError> {
    Ok(())
}

#[test]
fn test_parse_service_returns_service() {
    assert_eq!(parse(["service".to_owned()]), Ok(Verb::Service));
}

#[test]
fn test_parse_mcp_returns_mcp() {
    assert_eq!(parse(["mcp".to_owned()]), Ok(Verb::Mcp));
}

#[test]
fn test_parse_update_returns_update() {
    assert_eq!(parse(["update".to_owned()]), Ok(Verb::Update));
}

#[test]
fn test_version_requested_with_version_flag_returns_true() {
    assert!(version_requested(&["--version".to_owned()]));
}

#[test]
fn test_version_requested_with_version_flag_and_extra_returns_true() {
    assert!(version_requested(&[
        "--version".to_owned(),
        "extra".to_owned()
    ]));
}

#[test]
fn test_version_requested_with_other_flag_returns_false() {
    assert!(!version_requested(&["bogus".to_owned()]));
}

#[test]
fn test_version_requested_without_arguments_returns_false() {
    assert!(!version_requested(&[]));
}

#[test]
fn test_version_requested_after_a_verb_returns_false() {
    assert!(!version_requested(&[
        "service".to_owned(),
        "--version".to_owned()
    ]));
}

#[test]
fn test_version_banner_returns_the_package_version_and_newline() {
    assert_eq!(version_banner(), format!("{}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn test_parse_version_flag_returns_unknown() {
    assert_eq!(
        parse(["--version".to_owned()]),
        Err(VerbError::Unknown("--version".to_owned()))
    );
}

#[test]
fn test_parse_missing_returns_missing() {
    assert_eq!(parse(std::iter::empty::<String>()), Err(VerbError::Missing));
}

#[test]
fn test_parse_unknown_returns_unknown() {
    assert_eq!(
        parse(["bogus".to_owned()]),
        Err(VerbError::Unknown("bogus".to_owned()))
    );
}

#[test]
fn test_parse_extra_arguments_return_first_verb() {
    assert_eq!(
        parse(["service".to_owned(), "extra".to_owned()]),
        Ok(Verb::Service)
    );
}

#[test]
fn test_parse_update_with_extra_arguments_returns_update() {
    assert_eq!(
        parse(["update".to_owned(), "extra".to_owned()]),
        Ok(Verb::Update)
    );
}

#[test]
fn test_run_service_invokes_the_server() {
    // Arrange
    let calls = Cell::new(0_usize);

    // Act
    let result = run(
        ["service".to_owned()],
        || {
            calls.set(calls.get().saturating_add(1));
            Ok(())
        },
        unused_mcp,
        unused_update,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_run_service_returns_server_error() {
    // Arrange
    let expected = RunError::Server(ServerError::Io(io::ErrorKind::PermissionDenied));

    // Act
    let result = run(
        ["service".to_owned()],
        || Err(ServerError::Io(io::ErrorKind::PermissionDenied)),
        unused_mcp,
        unused_update,
    );

    // Assert
    assert_eq!(result, Err(expected));
}

#[test]
fn test_run_missing_returns_verb_error() {
    // Act
    let result = run(
        std::iter::empty::<String>(),
        || Ok(()),
        unused_mcp,
        unused_update,
    );

    // Assert
    assert_eq!(result, Err(RunError::Verb(VerbError::Missing)));
}

#[test]
fn test_run_mcp_invokes_handler() {
    // Arrange
    let calls = Cell::new(0_usize);

    // Act
    let result = run(
        ["mcp".to_owned()],
        || Ok(()),
        || {
            calls.set(calls.get().saturating_add(1));
            Ok(())
        },
        unused_update,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_run_mcp_propagates_handler_error() {
    // Arrange
    let expected = RunError::McpExit(1);

    // Act
    let result = run(
        ["mcp".to_owned()],
        || Ok(()),
        || Err(RunError::McpExit(1)),
        unused_update,
    );

    // Assert
    assert_eq!(result, Err(expected));
}

#[test]
fn test_run_update_invokes_handler() {
    // Arrange
    let calls = Cell::new(0_usize);

    // Act
    let result = run(
        ["update".to_owned()],
        || Ok(()),
        unused_mcp,
        || {
            calls.set(calls.get().saturating_add(1));
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_run_update_propagates_handler_error() {
    // Arrange
    let expected = RunError::Update(UpdateError::ApplyFailed);

    // Act
    let result = run(
        ["update".to_owned()],
        || Ok(()),
        unused_mcp,
        || Err(RunError::Update(UpdateError::ApplyFailed)),
    );

    // Assert
    assert_eq!(result, Err(expected));
}

#[test]
fn test_run_error_display_returns_each_message() {
    assert_eq!(
        RunError::Verb(VerbError::Missing).to_string(),
        "missing command verb; use service, mcp or update"
    );
    assert_eq!(
        RunError::Server(ServerError::Io(io::ErrorKind::PermissionDenied)).to_string(),
        "a server socket operation failed: PermissionDenied"
    );
    let client = ClientError::unavailable("no token");
    assert_eq!(
        RunError::McpClient(client).to_string(),
        "mcp client failed: unavailable: no token"
    );
    assert_eq!(
        RunError::McpExit(3).to_string(),
        "mcp front-end exited with status 3"
    );
    assert_eq!(
        RunError::Update(UpdateError::NotPrepared).to_string(),
        "update failed: no prepared update exists"
    );
    assert_eq!(
        RunError::Output(io::ErrorKind::WriteZero).to_string(),
        "failed to write the update result: WriteZero"
    );
}

#[test]
fn test_verb_service_display_returns_name() {
    assert_eq!(Verb::Service.to_string(), "service");
}

#[test]
fn test_verb_mcp_display_returns_name() {
    assert_eq!(Verb::Mcp.to_string(), "mcp");
}

#[test]
fn test_verb_update_display_returns_name() {
    assert_eq!(Verb::Update.to_string(), "update");
}

#[test]
fn test_verb_error_missing_display_returns_usage() {
    assert_eq!(
        VerbError::Missing.to_string(),
        "missing command verb; use service, mcp or update"
    );
}

#[test]
fn test_verb_error_unknown_display_returns_name() {
    assert_eq!(
        VerbError::Unknown("bogus".to_owned()).to_string(),
        "unknown command verb: bogus"
    );
}
