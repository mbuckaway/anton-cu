// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the binary entry point's start-up checks.

use super::{StartupError, home_from};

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
