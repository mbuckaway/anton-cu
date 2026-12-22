// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the binary entry point's start-up checks.

use std::cell::Cell;
use std::io::{self, Write};

use cu_core::update::UpdateError;
use cu_service::update::UpdateOutcome;

use super::{StartupError, finish_update, home_from, start};
use crate::cli::RunError;

#[test]
fn test_main_home_from_a_path_returns_it() {
    // Arrange
    let home = Some("/Users/ada".to_owned());

    // Act
    let result = home_from(home);

    // Assert
    assert_eq!(result, Ok("/Users/ada".to_owned()));
}

#[test]
fn test_main_home_from_an_empty_value_returns_the_typed_error() {
    // Arrange
    let home = Some(String::new());

    // Act
    let result = home_from(home);

    // Assert
    assert_eq!(result, Err(StartupError::HomeUnset));
}

#[test]
fn test_main_home_from_none_returns_the_typed_error() {
    // Arrange
    let home = None;

    // Act
    let result = home_from(home);

    // Assert
    assert_eq!(result, Err(StartupError::HomeUnset));
}

#[test]
fn test_main_startup_error_display_names_the_missing_home() {
    // Arrange
    let error = StartupError::HomeUnset;

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(message, "the HOME environment variable is not set");
}

#[test]
fn test_main_startup_error_display_forwards_a_verb_failure() {
    // Arrange
    let error = StartupError::Run(super::cli::RunError::Verb(super::cli::VerbError::Missing));

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(message, "missing command verb; use service, mcp or update");
}

#[test]
fn test_main_startup_error_display_names_the_version_output_failure() {
    // Arrange
    let error = StartupError::Output(io::ErrorKind::BrokenPipe);

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(message, "failed to write the version: BrokenPipe");
}

#[test]
fn test_main_start_version_without_home_writes_the_version() {
    // Arrange
    let mut stdout = Vec::new();
    let calls = Cell::new(0_usize);

    // Act
    let result = start(vec!["--version".to_owned()], None, &mut stdout, |_, _| {
        calls.set(calls.get().saturating_add(1));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        stdout,
        format!("{}\n", env!("CARGO_PKG_VERSION")).into_bytes()
    );
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_main_start_version_with_home_skips_the_verb() {
    // Arrange
    let mut stdout = Vec::new();
    let calls = Cell::new(0_usize);

    // Act
    let result = start(
        vec!["--version".to_owned()],
        Some("/Users/ada".to_owned()),
        &mut stdout,
        |_, _| {
            calls.set(calls.get().saturating_add(1));
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        stdout,
        format!("{}\n", env!("CARGO_PKG_VERSION")).into_bytes()
    );
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_main_start_version_failure_reports_the_output_error() {
    // Arrange
    let mut stdout = FailingWriter;
    let calls = Cell::new(0_usize);

    // Act
    let result = start(vec!["--version".to_owned()], None, &mut stdout, |_, _| {
        calls.set(calls.get().saturating_add(1));
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(StartupError::Output(io::ErrorKind::BrokenPipe)));
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_main_start_service_without_home_returns_home_unset() {
    // Arrange
    let mut stdout = Vec::new();
    let calls = Cell::new(0_usize);

    // Act
    let result = start(vec!["service".to_owned()], None, &mut stdout, |_, _| {
        calls.set(calls.get().saturating_add(1));
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(StartupError::HomeUnset));
    assert!(stdout.is_empty());
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_main_start_service_with_home_runs_the_verb() {
    // Arrange
    let mut stdout = Vec::new();
    let mut seen_home = None;
    let mut seen_args = Vec::new();

    // Act
    let result = start(
        vec!["service".to_owned()],
        Some("/Users/ada".to_owned()),
        &mut stdout,
        |home, command_args| {
            seen_home = Some(home);
            seen_args = command_args;
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert!(stdout.is_empty());
    assert_eq!(seen_home, Some("/Users/ada".to_owned()));
    assert_eq!(seen_args, ["service".to_owned()]);
}

#[test]
fn test_main_start_verb_failure_is_wrapped_as_run() {
    // Arrange
    let mut stdout = Vec::new();

    // Act
    let result = start(
        vec!["mcp".to_owned()],
        Some("/Users/ada".to_owned()),
        &mut stdout,
        |_, _| Err(RunError::McpExit(2)),
    );

    // Assert
    assert_eq!(result, Err(StartupError::Run(RunError::McpExit(2))));
}

#[test]
fn test_main_startup_error_display_reports_already_running() {
    // Arrange
    let error = StartupError::Run(RunError::Server(crate::server::ServerError::AlreadyRunning));

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(
        message,
        "already running: the single-instance lock is held by another instance"
    );
}

#[test]
fn test_main_run_mcp_without_token_reports_client_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange: an explicit temp home and an injected lookup that ignores ambient ANTON_CU_DATA_DIR.
    let temp = tempfile::tempdir()?;
    let home = temp.path().to_string_lossy().into_owned();

    // Act
    let result = super::run_mcp_with_env(&home, |_| None);

    // Assert
    assert!(matches!(result, Err(RunError::McpClient(_))));
    Ok(())
}

#[test]
fn test_main_finish_update_success_writes_ok_json() {
    // Arrange
    let mut out = Vec::new();
    let outcome = Ok(UpdateOutcome {
        version: "0.2.0".to_owned(),
    });

    // Act
    let result = finish_update(outcome, &mut out);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, b"{\"ok\":true}\n".to_vec());
}

#[test]
fn test_main_finish_update_failure_writes_error_code_and_returns_update_error() {
    // Arrange
    let mut out = Vec::new();

    // Act
    let result = finish_update(Err(UpdateError::NotPrepared), &mut out);

    // Assert
    assert_eq!(result, Err(RunError::Update(UpdateError::NotPrepared)));
    assert_eq!(
        out,
        b"{\"ok\":false,\"error_code\":\"update_not_prepared\"}\n".to_vec()
    );
}

#[test]
fn test_main_finish_update_output_failure_returns_output_error() {
    // Arrange
    let mut out: &mut [u8] = &mut [];
    let outcome = Ok(UpdateOutcome {
        version: "0.2.0".to_owned(),
    });

    // Act
    let result = finish_update(outcome, &mut out);

    // Assert
    assert_eq!(result, Err(RunError::Output(io::ErrorKind::WriteZero)));
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
