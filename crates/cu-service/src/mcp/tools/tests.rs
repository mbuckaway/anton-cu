// SPDX-License-Identifier: MIT

//! Unit tests for the MCP tool catalogue and its 20/21-tool surface.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{FULL_TOOL_COUNT, RELEASE_TOOL_COUNT, catalogue, entry, is_tool, names};

const DEBUG_TAP: &str = "debug_tap";
const DEBUG_TAP_ENUM_INDEX: usize = 17;

fn artifact_value(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/", "{}");
    let text = std::fs::read_to_string(path.replace("{}", name))?;
    Ok(serde_json::from_str(&text)?)
}

fn strip_descriptions(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("description");
            for child in object.values_mut() {
                strip_descriptions(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_descriptions(item);
            }
        }
        _ => {}
    }
}

fn expected_method_names() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let artifact = artifact_value("kimicu-uds-protocol.json")?;
    let methods = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("methodsInEnumOrder"))?;
    assert_eq!(methods.len(), FULL_TOOL_COUNT);
    assert_eq!(
        methods.get(DEBUG_TAP_ENUM_INDEX).and_then(Value::as_str),
        Some(DEBUG_TAP)
    );
    let names: Vec<String> = methods
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| std::io::Error::other("methodsInEnumOrder item"))?;
    let keep_debug_tap = cu_core::tools::debug_tap::available();
    Ok(names
        .into_iter()
        .filter(|name| keep_debug_tap || name != DEBUG_TAP)
        .collect())
}

fn assert_catalogue_matches_artifact(entries: &[Value]) -> Result<(), Box<dyn std::error::Error>> {
    let artifact = artifact_value("tool-schemas.json")?;
    let schemas = artifact["schemas"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("schemas"))?;
    assert_eq!(entries.len(), names().len());
    for entry in entries {
        let object = entry
            .as_object()
            .ok_or_else(|| std::io::Error::other("catalogue entry is not an object"))?;
        let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        assert_eq!(keys, BTreeSet::from(["name", "description", "inputSchema"]));
        let name = entry["name"]
            .as_str()
            .ok_or_else(|| std::io::Error::other("catalogue entry has no name"))?;
        assert_eq!(
            entry["description"].as_str(),
            cu_core::tools::description_for(name)
        );
        let actual = cu_core::tools::schema_for(name)
            .ok_or_else(|| std::io::Error::other(format!("missing generated schema {name}")))?;
        assert_eq!(entry["inputSchema"], actual);
        let artifact_entry = schemas
            .iter()
            .find(|item| item["name"].as_str() == Some(name))
            .ok_or_else(|| std::io::Error::other(format!("missing artifact schema {name}")))?;
        let mut expected = artifact_entry["inputSchema"].clone();
        strip_descriptions(&mut expected);
        assert_eq!(entry["inputSchema"], expected);
    }
    Ok(())
}

#[test]
fn test_tools_names_match_active_uds_methods() {
    // Arrange
    let expected = cu_core::tools::registry::active_methods();

    // Act
    let actual = names();

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_tools_names_count_follows_the_debug_tap_feature() {
    // Arrange
    let expected_count = RELEASE_TOOL_COUNT + usize::from(cu_core::tools::debug_tap::available());
    let expected_debug_tap = cu_core::tools::debug_tap::available();

    // Act
    let actual = names();

    // Assert
    assert_eq!(RELEASE_TOOL_COUNT, 20);
    assert_eq!(FULL_TOOL_COUNT, 21);
    assert_eq!(actual.len(), expected_count);
    assert_eq!(actual.contains(&DEBUG_TAP), expected_debug_tap);
}

#[test]
fn test_tools_names_match_the_protocol_artifact_order() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let expected = expected_method_names()?;

    // Act
    let actual: Vec<String> = names().iter().map(|name| (*name).to_owned()).collect();

    // Assert
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn test_tools_catalogue_lists_every_active_tool_with_its_pinned_schema()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let expected_names = names();

    // Act
    let entries = catalogue();

    // Assert
    let listed: Vec<&str> = entries
        .iter()
        .filter_map(|value| value["name"].as_str())
        .collect();
    assert_eq!(listed, expected_names);
    assert_eq!(entries.len(), expected_names.len());
    assert_catalogue_matches_artifact(&entries)?;
    Ok(())
}

#[test]
fn test_tools_is_tool_known_name_returns_true() {
    // Arrange
    let name = "list_apps";

    // Act
    let result = is_tool(name);

    // Assert
    assert!(result);
}

#[test]
fn test_tools_is_tool_unknown_name_returns_false() {
    // Arrange
    let name = "not_a_tool";

    // Act
    let result = is_tool(name);

    // Assert
    assert!(!result);
}

#[test]
fn test_tools_entry_unknown_name_returns_an_empty_object_schema() {
    // Arrange
    let expected = json!({
        "name": "not_a_tool",
        "inputSchema": {"type": "object"},
    });

    // Act
    let value = entry("not_a_tool");

    // Assert
    assert_eq!(value, expected);
}

#[test]
fn test_tools_catalogue_uses_only_anton_names() {
    // Arrange & Act
    let serialized = serde_json::to_string(&catalogue()).expect("catalogue serializes");
    let lower = serialized.to_lowercase();

    // Assert
    assert!(
        !lower.contains("kimi") && !lower.contains("moonshot"),
        "MCP tool catalogue must not expose Kimi oracle names"
    );
    assert!(
        names()
            .iter()
            .all(|name| !name.to_lowercase().contains("kimi")),
        "MCP tool names must not expose Kimi oracle names"
    );
}
