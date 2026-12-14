// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the command verb parser.

use std::cell::Cell;
use std::io;

use super::{RunError, Verb, VerbError, parse, run};
use crate::server::ServerError;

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
fn test_run_service_invokes_the_server() {
    // Arrange
    let calls = Cell::new(0_usize);

    // Act
    let result = run(["service".to_owned()], || {
        calls.set(calls.get().saturating_add(1));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(calls.get(), 1);
}

#[test]
fn test_run_service_returns_server_error() {
    // Arrange
    let expected = RunError::Server(ServerError::Io(io::ErrorKind::PermissionDenied));

    // Act
    let result = run(["service".to_owned()], || {
        Err(ServerError::Io(io::ErrorKind::PermissionDenied))
    });

    // Assert
    assert_eq!(result, Err(expected));
}

#[test]
fn test_run_missing_returns_verb_error() {
    // Act
    let result = run(std::iter::empty::<String>(), || Ok(()));

    // Assert
    assert_eq!(result, Err(RunError::Verb(VerbError::Missing)));
}

#[test]
fn test_run_mcp_returns_unimplemented() {
    assert_eq!(
        run(["mcp".to_owned()], || Ok(())),
        Err(RunError::Verb(VerbError::Unimplemented(Verb::Mcp)))
    );
}

#[test]
fn test_run_update_returns_unimplemented() {
    assert_eq!(
        run(["update".to_owned()], || Ok(())),
        Err(RunError::Verb(VerbError::Unimplemented(Verb::Update)))
    );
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

#[test]
fn test_verb_error_unimplemented_display_returns_verb() {
    assert_eq!(
        VerbError::Unimplemented(Verb::Mcp).to_string(),
        "command verb not implemented: mcp"
    );
}
