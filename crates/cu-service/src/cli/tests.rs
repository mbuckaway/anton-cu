// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the command verb parser.

use super::{Verb, VerbError, parse, run};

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
fn test_run_service_returns_unimplemented() {
    assert_eq!(
        run(Verb::Service),
        Err(VerbError::Unimplemented(Verb::Service))
    );
}

#[test]
fn test_run_mcp_returns_unimplemented() {
    assert_eq!(run(Verb::Mcp), Err(VerbError::Unimplemented(Verb::Mcp)));
}

#[test]
fn test_run_update_returns_unimplemented() {
    assert_eq!(
        run(Verb::Update),
        Err(VerbError::Unimplemented(Verb::Update))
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
