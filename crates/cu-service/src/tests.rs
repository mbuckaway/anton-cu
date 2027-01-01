// SPDX-License-Identifier: MIT

//! Unit tests for the binary entry point's exit codes, version and update result.

use std::io::{self, Cursor};

use cu_core::update::UpdateError;
use cu_service::update::UpdateOutcome;

use super::cli::{
    EXIT_FAILURE, EXIT_OK, EXIT_USAGE, RunError, entry_with, finish_update, version_banner,
};

#[test]
fn test_main_entry_version_without_home_writes_the_banner() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["--version".to_owned()],
        None,
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(stdout, version_banner().as_bytes().to_vec());
    assert_eq!(stderr, Vec::<u8>::new());
}

#[test]
fn test_main_entry_version_output_failure_returns_failure() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout: &mut [u8] = &mut [];
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["--version".to_owned()],
        None,
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    assert_eq!(
        String::from_utf8(stderr).unwrap_or_default(),
        "failed to write the version: WriteZero\n"
    );
}

#[test]
fn test_main_entry_help_output_failure_returns_failure() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout: &mut [u8] = &mut [];
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["--help".to_owned()],
        None,
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );

    // Assert
    assert_eq!(code, EXIT_FAILURE);
}

#[test]
fn test_main_entry_help_without_home_lists_tools_and_session() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["--help".to_owned()],
        None,
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );
    let text = String::from_utf8(stdout).unwrap_or_default();

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(stderr, Vec::<u8>::new());
    assert!(text.contains("list-apps"));
    assert!(text.contains("get-app-state"));
    assert!(text.contains("event-stream-start"));
    assert!(text.contains("session"));
    assert!(text.contains("service"));
    assert!(text.contains("mcp"));
    assert!(text.contains("update"));
}

#[test]
fn test_main_entry_unknown_subcommand_returns_usage_exit_code() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["bogus".to_owned()],
        Some("/Users/ada".to_owned()),
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );
    let text = String::from_utf8(stderr).unwrap_or_default();

    // Assert
    assert_eq!(code, EXIT_USAGE);
    assert!(text.contains("bogus"), "stderr: {text}");
}

#[test]
fn test_main_entry_missing_subcommand_returns_usage_exit_code() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        Vec::new(),
        Some("/Users/ada".to_owned()),
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );
    let text = String::from_utf8(stderr).unwrap_or_default();

    // Assert
    assert_eq!(code, EXIT_USAGE);
    assert!(text.contains("Usage"), "stderr: {text}");
}

#[test]
fn test_main_entry_missing_home_returns_failure() {
    // Arrange
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["list-apps".to_owned()],
        None,
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    assert_eq!(
        String::from_utf8(stderr).unwrap_or_default(),
        "the HOME environment variable is not set\n"
    );
}

#[test]
fn test_main_entry_mcp_without_token_reports_client_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().to_string_lossy().into_owned();
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["mcp".to_owned()],
        Some(home),
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );
    let text = String::from_utf8(stderr)?;

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    assert!(stdout.is_empty());
    assert!(text.starts_with("client failed: unavailable: cannot read the runtime token: "));
    Ok(())
}

#[test]
fn test_main_entry_tool_without_token_reports_client_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().to_string_lossy().into_owned();
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let code = entry_with(
        vec!["list-apps".to_owned()],
        Some(home),
        false,
        &mut stdin,
        &mut stdout,
        &mut stderr,
        |_| None,
    );
    let text = String::from_utf8(stderr)?;

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    assert!(stdout.is_empty());
    assert!(text.starts_with("client failed: unavailable: cannot read the runtime token: "));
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
    assert_eq!(
        RunError::Update(UpdateError::NotPrepared).to_string(),
        "update failed: no prepared update exists"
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
