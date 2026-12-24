// SPDX-License-Identifier: LicenseRef-Proprietary

//! The MCP tool surface: the same active names and input schemas as UDS.

use serde_json::{Value, json};

/// The number of tools in the release surface (RD-19/D-22).
pub const RELEASE_TOOL_COUNT: usize = 20;

/// The number of tools with the `debug-tap` feature enabled.
pub const FULL_TOOL_COUNT: usize = 21;

/// Return the active tool names in UDS tag order.
#[must_use]
pub fn names() -> &'static [&'static str] {
    cu_core::tools::registry::active_methods()
}

/// Return the `tools/list` entries in active tool order.
#[must_use]
pub fn catalogue() -> Vec<Value> {
    names().iter().map(|name| entry(name)).collect()
}

/// Return one `tools/list` entry for `name`.
fn entry(name: &str) -> Value {
    let schema = cu_core::tools::schema_for(name).unwrap_or_else(empty_schema);
    match cu_core::tools::description_for(name) {
        Some(description) => json!({
            "name": name,
            "description": description,
            "inputSchema": schema,
        }),
        None => json!({
            "name": name,
            "inputSchema": schema,
        }),
    }
}

/// Return the fallback schema for a name without a generated schema.
fn empty_schema() -> Value {
    json!({"type": "object"})
}

/// Report whether `name` is one of the active frozen tools.
#[must_use]
pub fn is_tool(name: &str) -> bool {
    names().contains(&name)
}

#[cfg(test)]
mod tests;
