// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Kimi Code adapter over `$KIMI_CODE_HOME/mcp.json` or
//! `~/.kimi-code/mcp.json`.
//!
//! The file is plain strict JSON. The merge preserves every sibling server and
//! top-level key, emits no `type` or `transport`, and fails closed on a BOM,
//! comments, trailing commas or an untrusted directory.

use std::path::PathBuf;

use cu_core::agentconfig::{
    AdapterError, AgentId, ApplyResult, Conflict, Outcome, Ownership, SAFARIDRIVER_PATH,
    classify_entry, safari_args, safari_conflict,
};
use serde_json::{Map, Value, json};

use super::detect::{
    AgentHost, CommandSpec, Resolution, check_trusted_dir, check_trusted_file, find_on_path,
};
use super::journal;

const KIMI_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Return the Kimi Code host path when its binary is detected.
#[must_use]
pub fn detect(host: &AgentHost) -> Option<PathBuf> {
    let local = host.kimi_home().join("bin").join("kimi");
    let candidates: Vec<PathBuf> = if super::detect::is_executable(&local) {
        let mut paths = vec![local];
        if let Some(on_path) = find_on_path(host, "kimi") {
            paths.push(on_path);
        }
        paths
    } else {
        find_on_path(host, "kimi").into_iter().collect()
    };
    candidates
        .iter()
        .any(|program| confirm_version(host, program))
        .then(|| host.kimi_config())
}

fn confirm_version(host: &AgentHost, program: &std::path::Path) -> bool {
    let spec = CommandSpec {
        program: program.to_path_buf(),
        args: vec!["--version".to_owned()],
    };
    matches!(host.runner().run(spec), Ok(output) if output.success)
}

/// Return the Kimi Code user-scope configuration path.
#[must_use]
pub fn config_path(host: &AgentHost) -> PathBuf {
    host.kimi_config()
}

fn unparsable(reason: &str) -> AdapterError {
    AdapterError::Unparsable {
        reason: reason.to_owned(),
    }
}

fn load(host: &AgentHost) -> Result<Option<Value>, AdapterError> {
    check_trusted_dir(&host.kimi_home(), host.uid())?;
    let path = host.kimi_config();
    check_trusted_file(&path, host.uid())?;
    match std::fs::read(&path) {
        Ok(bytes) => {
            if bytes.starts_with(&KIMI_BOM) {
                return Err(unparsable("the file starts with a BOM"));
            }
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|_| unparsable("the file is not strict JSON"))?;
            if !value.is_object() {
                return Err(unparsable("the root is not an object"));
            }
            Ok(Some(value))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AdapterError::Io(error.kind())),
    }
}

enum Existing {
    Absent,
    Present { command: String, args: Vec<String> },
}

fn servers_object(value: &Value) -> Result<Option<&Map<String, Value>>, AdapterError> {
    let Some(root) = value.as_object() else {
        return Err(unparsable("the root is not an object"));
    };
    match root.get("mcpServers") {
        None => Ok(None),
        Some(servers) => servers
            .as_object()
            .map(Some)
            .ok_or_else(|| unparsable("mcpServers is not an object")),
    }
}

fn existing_entry(value: &Value) -> Result<Existing, AdapterError> {
    let Some(servers) = servers_object(value)? else {
        return Ok(Existing::Absent);
    };
    let Some(entry) = servers.get("safari-mcp") else {
        return Ok(Existing::Absent);
    };
    let Some(object) = entry.as_object() else {
        return Ok(Existing::Present {
            command: "<not an object>".to_owned(),
            args: Vec::new(),
        });
    };
    let command = object
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let args = object
        .get("args")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Ok(Existing::Present { command, args })
}

fn entry_json() -> Value {
    json!({
        "command": SAFARIDRIVER_PATH,
        "args": safari_args(),
    })
}

fn encode(value: &Value) -> Result<Vec<u8>, AdapterError> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| AdapterError::Refused {
        reason: format!("cannot encode mcp.json: {error}"),
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn conflict_for(command: &str, args: &[String]) -> Conflict {
    safari_conflict(AgentId::KimiCode, command, args)
}

/// Resolve the existing Kimi Code entry.
///
/// # Errors
///
/// Return a trust, parse or I/O refusal.
pub fn resolve(host: &AgentHost) -> Result<Resolution, AdapterError> {
    let path = host.kimi_config();
    let Some(value) = load(host)? else {
        return Ok(Resolution::new(Ownership::Absent, None, path));
    };
    match existing_entry(&value)? {
        Existing::Absent => Ok(Resolution::new(Ownership::Absent, None, path)),
        Existing::Present { command, args } => {
            let ownership = classify_entry(true, &command, &args);
            let diff = if ownership == Ownership::Conflict {
                Some(conflict_for(&command, &args).diff)
            } else {
                None
            };
            Ok(Resolution::new(ownership, diff, path))
        }
    }
}

/// Enable the entry, merging it into the user-scope `mcp.json`.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn enable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let path = host.kimi_config();
    let Some(mut value) = load(host)? else {
        let mut servers = Map::new();
        servers.insert("safari-mcp".to_owned(), entry_json());
        let mut root = Map::new();
        root.insert("mcpServers".to_owned(), Value::Object(servers));
        let bytes = encode(&Value::Object(root))?;
        let id = journal::commit_write(
            AgentId::KimiCode,
            &path,
            &bytes,
            host.state_root(),
            timestamp,
            Outcome::Written,
        )?;
        return Ok(ApplyResult {
            agent: AgentId::KimiCode,
            path,
            outcome: Outcome::Written,
            journal_id: Some(id),
        });
    };
    match existing_entry(&value)? {
        Existing::Present { command, args } => {
            if classify_entry(true, &command, &args) == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::KimiCode, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            let id = journal::record_entry(
                host.state_root(),
                AgentId::KimiCode,
                &path,
                Outcome::AlreadyEquivalent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::KimiCode,
                path,
                outcome: Outcome::AlreadyEquivalent,
                journal_id: Some(id),
            })
        }
        Existing::Absent => {
            let root = value
                .as_object_mut()
                .ok_or_else(|| unparsable("the root is not an object"))?;
            let servers_value = root
                .entry("mcpServers".to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            let servers = servers_value
                .as_object_mut()
                .ok_or_else(|| unparsable("mcpServers is not an object"))?;
            servers.insert("safari-mcp".to_owned(), entry_json());
            let bytes = encode(&value)?;
            let id = journal::commit_write(
                AgentId::KimiCode,
                &path,
                &bytes,
                host.state_root(),
                timestamp,
                Outcome::Written,
            )?;
            Ok(ApplyResult {
                agent: AgentId::KimiCode,
                path,
                outcome: Outcome::Written,
                journal_id: Some(id),
            })
        }
    }
}

/// Remove the entry only when it still matches what Anton-CU wrote.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn disable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let path = host.kimi_config();
    let Some(mut value) = load(host)? else {
        return record_absent(host, &path, timestamp);
    };
    match existing_entry(&value)? {
        Existing::Absent => record_absent(host, &path, timestamp),
        Existing::Present { command, args } => {
            if classify_entry(true, &command, &args) == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::KimiCode, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            let root = value
                .as_object_mut()
                .ok_or_else(|| unparsable("the root is not an object"))?;
            if let Some(Value::Object(servers)) = root.get_mut("mcpServers") {
                servers.remove("safari-mcp");
            }
            let bytes = encode(&value)?;
            let id = journal::commit_write(
                AgentId::KimiCode,
                &path,
                &bytes,
                host.state_root(),
                timestamp,
                Outcome::Removed,
            )?;
            Ok(ApplyResult {
                agent: AgentId::KimiCode,
                path,
                outcome: Outcome::Removed,
                journal_id: Some(id),
            })
        }
    }
}

fn record_absent(
    host: &AgentHost,
    path: &std::path::Path,
    timestamp: u64,
) -> Result<ApplyResult, AdapterError> {
    let id = journal::record_entry(
        host.state_root(),
        AgentId::KimiCode,
        path,
        Outcome::SkippedAbsent,
        "",
        timestamp,
    )?;
    Ok(ApplyResult {
        agent: AgentId::KimiCode,
        path: path.to_path_buf(),
        outcome: Outcome::SkippedAbsent,
        journal_id: Some(id),
    })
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
