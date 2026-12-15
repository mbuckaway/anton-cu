// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the pseudo-tools and the tool-description rule.

use cu_core::tools::{all_schemas, control_panel, registry};
use serde_json::{Value, json};

fn tool_schemas_artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/tool-schemas.json"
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
    let mut descriptions = Vec::new();
    collect_descriptions(&artifact["schemas"], &mut descriptions);
    let catalog = serde_json::to_value(all_schemas())?;
    let catalog_text = serde_json::to_string(&catalog)?;

    // Act
    let copied = descriptions
        .iter()
        .filter(|description| {
            !description.is_empty() && catalog_text.contains(description.as_str())
        })
        .count();
    let description_keys = count_description_keys(&catalog);

    // Assert
    assert!(
        !descriptions.is_empty(),
        "the artifact carries description prose to exclude"
    );
    assert_eq!((copied, description_keys), (0, 0));
    Ok(())
}
