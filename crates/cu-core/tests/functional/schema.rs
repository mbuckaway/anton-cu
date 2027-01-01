// SPDX-License-Identifier: MIT

//! Functional tests for the pseudo-tools and the tool-description rule.

use cu_core::tools::{all_schemas, control_panel, description_for, registry, schema_for};
use serde_json::{Value, json};

fn tool_schemas_artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/tool-schemas.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn schema_descriptions_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/tools/schema-descriptions.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn collect_descriptions(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(description)) = object.get("description") {
                out.push(description.clone());
            }
            for child in object.values() {
                collect_descriptions(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_descriptions(item, out);
            }
        }
        _ => {}
    }
}

fn count_description_keys(value: &Value) -> usize {
    match value {
        Value::Object(object) => {
            let own = usize::from(object.contains_key("description"));
            own + object.values().map(count_description_keys).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(count_description_keys).sum(),
        _ => 0,
    }
}

#[test]
fn sch19_control_panel_open() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let literal = b"control_panel.open";
    let reply: Value = serde_json::from_slice(control_panel::OK_REPLY)?;

    // Act
    let tool_open = control_panel::open(literal);
    let rejected = control_panel::open(b"control_panel.open ");

    // Assert
    assert_eq!(literal.len(), 18);
    assert_eq!(control_panel::OPEN_LITERAL.as_slice(), literal.as_slice());
    assert_eq!(tool_open, Some(control_panel::OK_REPLY));
    assert_eq!(rejected, None);
    assert_eq!(reply, json!({"ok": true}));
    assert_eq!(
        registry::resolve("control_panel.open"),
        Err(registry::UnknownTool::new("control_panel.open"))
    );
    Ok(())
}

#[test]
fn sch20_control_panel_open_bu() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let literal = b"control_panel.open_bu";
    let reply: Value = serde_json::from_slice(control_panel::OK_REPLY)?;

    // Act
    let tool_open_bu = control_panel::open_bu(literal);
    let distinct_from_open = control_panel::open(literal);

    // Assert
    assert_eq!(literal.len(), 21);
    assert_eq!(
        control_panel::OPEN_BU_LITERAL.as_slice(),
        literal.as_slice()
    );
    assert_eq!(tool_open_bu, Some(control_panel::OK_REPLY));
    assert_eq!(distinct_from_open, None);
    assert_eq!(reply, json!({"ok": true}));
    assert_eq!(
        registry::resolve("control_panel.open_bu"),
        Err(registry::UnknownTool::new("control_panel.open_bu"))
    );
    Ok(())
}

#[test]
fn sch23_tool_descriptions() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = tool_schemas_artifact()?;
    let mut artifact_descriptions = Vec::new();
    collect_descriptions(&artifact["schemas"], &mut artifact_descriptions);
    let catalog = serde_json::to_value(all_schemas())?;
    let catalog_text = serde_json::to_string(&catalog)?;
    let fixture = schema_descriptions_fixture()?;
    let observed = &fixture["observed"];
    let tools = observed["tools"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("observed.tools"))?;
    let fixture_names: Vec<String> = tools
        .iter()
        .map(|tool| {
            tool["name"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| std::io::Error::other("observed.tools name"))
        })
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    let fixture_descriptions: Vec<String> = tools
        .iter()
        .map(|tool| {
            tool["description"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| std::io::Error::other("observed.tools description"))
        })
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    let expected_names: Vec<String> = observed["names"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("observed.names"))?
        .iter()
        .map(|name| {
            name.as_str()
                .map(str::to_owned)
                .ok_or_else(|| std::io::Error::other("observed.names item"))
        })
        .collect::<Result<Vec<String>, std::io::Error>>()?;

    // Act
    let source_descriptions: Vec<String> = fixture_names
        .iter()
        .map(|name| {
            description_for(name)
                .map(str::to_owned)
                .ok_or_else(|| std::io::Error::other(format!("missing description for {name}")))
        })
        .collect::<Result<Vec<String>, std::io::Error>>()?;
    let copied = artifact_descriptions
        .iter()
        .filter(|description| {
            !description.is_empty() && catalog_text.contains(description.as_str())
        })
        .count();
    let description_keys = count_description_keys(&catalog);
    // The oracle debug_tap description names the Kimi log path; the Anton-CU
    // build intentionally logs to the anton-cu path instead.
    let expected_descriptions: Vec<String> = fixture_descriptions
        .iter()
        .map(|description| description.replace("/tmp/kimicu-pidtap-", "/tmp/anton-cu-pidtap-"))
        .collect();

    // Assert
    assert!(
        !artifact_descriptions.is_empty(),
        "the artifact carries description prose to exclude"
    );
    assert_eq!((copied, description_keys), (0, 0));
    assert_eq!(observed["tool_count"], json!(21));
    assert_eq!(observed["names"], json!(fixture_names));
    assert_eq!(fixture_names, expected_names);
    assert_eq!(source_descriptions, expected_descriptions);
    assert!(
        source_descriptions.iter().all(|description| {
            let lower = description.to_lowercase();
            !lower.contains("kimi") && !lower.contains("moonshot")
        }),
        "MCP tool descriptions must use Anton-CU names, never Kimi oracle names"
    );
    assert_eq!(
        observed["encoding_validation"]["tool_descriptions_utf8_valid"],
        json!(true)
    );
    assert_eq!(
        observed["encoding_validation"]["mojibake_absent"],
        json!(true)
    );
    assert!(
        source_descriptions
            .iter()
            .all(|description| !description.contains('\u{FFFD}')
                && !description.contains("Ã")
                && !description.contains("â€"))
    );
    assert!(
        source_descriptions
            .iter()
            .any(|description| description.contains('×'))
    );
    assert!(
        source_descriptions
            .iter()
            .any(|description| description.contains('—'))
    );
    assert!(
        source_descriptions
            .iter()
            .any(|description| description.contains('…'))
    );
    assert!(
        source_descriptions
            .iter()
            .any(|description| description.contains('→'))
    );
    assert_eq!(
        fixture_names
            .iter()
            .filter(|name| schema_for(name).is_some())
            .count(),
        fixture_names.len()
    );
    Ok(())
}
