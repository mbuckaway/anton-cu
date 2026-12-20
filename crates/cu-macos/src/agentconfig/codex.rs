// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Codex adapter over `~/.codex/config.toml` with `toml_edit`.
//!
//! The edit is format-preserving: unrelated tables, keys and comments stay
//! intact. Disable is the soft off `enabled = false`; explicit removal drops
//! the table only when it still matches what Anton-CU wrote.

use std::path::PathBuf;

use cu_core::agentconfig::{
    AdapterError, AgentId, ApplyResult, Conflict, Outcome, Ownership, SAFARIDRIVER_ARG,
    SAFARIDRIVER_PATH, classify_entry, safari_args, safari_conflict,
};
use toml_edit::{Array, DocumentMut, Item, Table};

use super::detect::{self, AgentHost, Resolution, check_trusted_dir, check_trusted_file};
use super::journal;

/// Return the Codex host detection.
#[must_use]
pub fn detect_agent(host: &AgentHost) -> Option<PathBuf> {
    detect::detect_codex(host)
}

/// Return the Codex configuration path.
#[must_use]
pub fn config_path(host: &AgentHost) -> PathBuf {
    host.codex_config()
}

enum Existing {
    Absent,
    Present {
        command: String,
        args: Vec<String>,
        enabled: Option<bool>,
        is_table: bool,
    },
}

fn parse_document(bytes: &[u8]) -> Result<DocumentMut, AdapterError> {
    let text = std::str::from_utf8(bytes).map_err(|_| AdapterError::Unparsable {
        reason: "the config is not valid UTF-8".to_owned(),
    })?;
    text.parse::<DocumentMut>()
        .map_err(|error| AdapterError::Unparsable {
            reason: error.to_string(),
        })
}

fn load(host: &AgentHost) -> Result<DocumentMut, AdapterError> {
    check_trusted_dir(&host.codex_dir(), host.uid())?;
    let path = host.codex_config();
    check_trusted_file(&path, host.uid())?;
    match std::fs::read(&path) {
        Ok(bytes) => parse_document(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(DocumentMut::new()),
        Err(error) => Err(AdapterError::Io(error.kind())),
    }
}

fn entry_in(document: &DocumentMut) -> Result<Existing, AdapterError> {
    let Some(servers_item) = document.get("mcp_servers") else {
        return Ok(Existing::Absent);
    };
    let Some(servers) = servers_item.as_table() else {
        return Err(AdapterError::Unparsable {
            reason: "mcp_servers is not a table".to_owned(),
        });
    };
    let Some(entry_item) = servers.get("safari-mcp") else {
        return Ok(Existing::Absent);
    };
    let Some(table) = entry_item.as_table() else {
        return Ok(Existing::Present {
            command: "<not a table>".to_owned(),
            args: Vec::new(),
            enabled: None,
            is_table: false,
        });
    };
    let command = table
        .get("command")
        .and_then(Item::as_str)
        .unwrap_or_default()
        .to_owned();
    let args = table
        .get("args")
        .and_then(Item::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(toml_edit::Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let enabled = table.get("enabled").and_then(Item::as_bool);
    Ok(Existing::Present {
        command,
        args,
        enabled,
        is_table: true,
    })
}

fn conflict_for(command: &str, args: &[String]) -> Conflict {
    safari_conflict(AgentId::Codex, command, args)
}

/// Resolve the existing Codex entry.
///
/// # Errors
///
/// Return a trust, parse or I/O refusal.
pub fn resolve(host: &AgentHost) -> Result<Resolution, AdapterError> {
    let document = load(host)?;
    let path = host.codex_config();
    match entry_in(&document)? {
        Existing::Absent => Ok(Resolution::new(Ownership::Absent, None, path)),
        Existing::Present {
            command,
            args,
            enabled,
            ..
        } => {
            let ownership = classify_entry(true, &command, &args);
            let diff = if ownership == Ownership::Conflict {
                Some(conflict_for(&command, &args).diff)
            } else {
                None
            };
            let mut resolution = Resolution::new(ownership, diff, path);
            resolution.enabled = ownership == Ownership::Equivalent && enabled != Some(false);
            Ok(resolution)
        }
    }
}

fn ensure_servers_table(document: &mut DocumentMut) -> Result<&mut Table, AdapterError> {
    if !document.contains_key("mcp_servers") {
        document.insert("mcp_servers", Item::Table(Table::new()));
    }
    document
        .get_mut("mcp_servers")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| AdapterError::Unparsable {
            reason: "mcp_servers is not a table".to_owned(),
        })
}

fn new_entry_table() -> Table {
    let mut table = Table::new();
    table.insert("command", toml_edit::value(SAFARIDRIVER_PATH));
    let mut array = Array::new();
    array.push(SAFARIDRIVER_ARG);
    for extra in safari_args().iter().skip(1) {
        array.push(extra.as_str());
    }
    table.insert("args", toml_edit::Value::Array(array).into());
    table
}

fn set_enabled(document: &mut DocumentMut, value: bool) -> Result<(), AdapterError> {
    let servers = ensure_servers_table(document)?;
    let entry = servers
        .get_mut("safari-mcp")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| AdapterError::Unparsable {
            reason: "safari-mcp is not a table".to_owned(),
        })?;
    entry.insert("enabled", toml_edit::value(value));
    Ok(())
}

/// Enable the entry or leave an equivalent entry in place.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn enable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let mut document = load(host)?;
    let path = host.codex_config();
    match entry_in(&document)? {
        Existing::Absent => {
            let servers = ensure_servers_table(&mut document)?;
            servers.insert("safari-mcp", Item::Table(new_entry_table()));
            let bytes = document.to_string().into_bytes();
            let id = journal::commit_write(
                AgentId::Codex,
                &path,
                &bytes,
                host.state_root(),
                timestamp,
                Outcome::Written,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::Written,
                journal_id: Some(id),
            })
        }
        Existing::Present {
            command,
            args,
            enabled,
            is_table,
        } => {
            if !is_table || classify_entry(true, &command, &args) == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::Codex, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            if enabled == Some(false) {
                set_enabled(&mut document, true)?;
                let bytes = document.to_string().into_bytes();
                let id = journal::commit_write(
                    AgentId::Codex,
                    &path,
                    &bytes,
                    host.state_root(),
                    timestamp,
                    Outcome::Written,
                )?;
                return Ok(ApplyResult {
                    agent: AgentId::Codex,
                    path,
                    outcome: Outcome::Written,
                    journal_id: Some(id),
                });
            }
            let id = journal::record_entry(
                host.state_root(),
                AgentId::Codex,
                &path,
                Outcome::AlreadyEquivalent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::AlreadyEquivalent,
                journal_id: Some(id),
            })
        }
    }
}

/// Soft-disable the entry with `enabled = false`, preserving the table.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn disable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let mut document = load(host)?;
    let path = host.codex_config();
    match entry_in(&document)? {
        Existing::Absent => {
            let id = journal::record_entry(
                host.state_root(),
                AgentId::Codex,
                &path,
                Outcome::SkippedAbsent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::SkippedAbsent,
                journal_id: Some(id),
            })
        }
        Existing::Present {
            command,
            args,
            is_table,
            ..
        } => {
            if !is_table || classify_entry(true, &command, &args) == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::Codex, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            set_enabled(&mut document, false)?;
            let bytes = document.to_string().into_bytes();
            let id = journal::commit_write(
                AgentId::Codex,
                &path,
                &bytes,
                host.state_root(),
                timestamp,
                Outcome::Removed,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::Removed,
                journal_id: Some(id),
            })
        }
    }
}

/// Remove the table only when it still matches what Anton-CU wrote.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn remove_entry(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let mut document = load(host)?;
    let path = host.codex_config();
    match entry_in(&document)? {
        Existing::Absent => {
            let id = journal::record_entry(
                host.state_root(),
                AgentId::Codex,
                &path,
                Outcome::SkippedAbsent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::SkippedAbsent,
                journal_id: Some(id),
            })
        }
        Existing::Present {
            command,
            args,
            is_table,
            ..
        } => {
            if !is_table || classify_entry(true, &command, &args) == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::Codex, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            let servers = ensure_servers_table(&mut document)?;
            servers.remove("safari-mcp");
            let bytes = document.to_string().into_bytes();
            let id = journal::commit_write(
                AgentId::Codex,
                &path,
                &bytes,
                host.state_root(),
                timestamp,
                Outcome::Removed,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Codex,
                path,
                outcome: Outcome::Removed,
                journal_id: Some(id),
            })
        }
    }
}

/// Apply the enable or disable operation.
///
/// # Errors
///
/// Return the adapter refusal.
pub fn apply(host: &AgentHost, enabled: bool, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    if enabled {
        enable(host, timestamp)
    } else {
        disable(host, timestamp)
    }
}
