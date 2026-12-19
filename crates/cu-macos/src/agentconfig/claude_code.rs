// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Claude Code adapter over its own `claude mcp` CLI.
//!
//! Detection reads the host path or the CLI; ownership, add and remove use
//! `claude mcp get`, `claude mcp add --scope user` and `claude mcp remove`.
//! A missing CLI leaves the agent copy-only.

use std::path::{Path, PathBuf};

use cu_core::agentconfig::{
    AdapterError, AgentId, ApplyResult, Outcome, Ownership, SAFARIDRIVER_ARG, SAFARIDRIVER_PATH,
    classify_entry, safari_conflict, sha256_hex,
};

use super::detect::{self, AgentHost, CommandOutput, CommandSpec, Resolution, find_on_path};
use super::journal;

/// Return the Claude Code host detection.
#[must_use]
pub fn detect_agent(host: &AgentHost) -> Option<PathBuf> {
    detect::detect_claude(host)
}

/// Return the `claude` CLI path on PATH.
#[must_use]
pub fn cli_path(host: &AgentHost) -> Option<PathBuf> {
    find_on_path(host, "claude")
}

/// Build the `claude mcp get safari-mcp` command.
#[must_use]
pub fn get_spec(program: &Path) -> CommandSpec {
    CommandSpec {
        program: program.to_path_buf(),
        args: vec!["mcp".to_owned(), "get".to_owned(), "safari-mcp".to_owned()],
    }
}

/// Build the exact `claude mcp add --scope user` command.
#[must_use]
pub fn add_spec(program: &Path) -> CommandSpec {
    CommandSpec {
        program: program.to_path_buf(),
        args: vec![
            "mcp".to_owned(),
            "add".to_owned(),
            "--scope".to_owned(),
            "user".to_owned(),
            "safari-mcp".to_owned(),
            "--".to_owned(),
            SAFARIDRIVER_PATH.to_owned(),
            SAFARIDRIVER_ARG.to_owned(),
        ],
    }
}

/// Build the `claude mcp remove --scope user safari-mcp` command.
#[must_use]
pub fn remove_spec(program: &Path) -> CommandSpec {
    CommandSpec {
        program: program.to_path_buf(),
        args: vec![
            "mcp".to_owned(),
            "remove".to_owned(),
            "--scope".to_owned(),
            "user".to_owned(),
            "safari-mcp".to_owned(),
        ],
    }
}

fn entry_hash() -> String {
    sha256_hex(
        format!("command = {SAFARIDRIVER_PATH:?}\nargs = [{SAFARIDRIVER_ARG:?}]\n").as_bytes(),
    )
}

fn strip_prefix_ignoring_ascii_case<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let head = line.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        line.get(prefix.len()..)
    } else {
        None
    }
}

fn parse_args_value(value: Option<&serde_json::Value>) -> Vec<String> {
    match value {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_owned)
            .collect(),
        Some(serde_json::Value::String(text)) => {
            text.split_whitespace().map(str::to_owned).collect()
        }
        _ => Vec::new(),
    }
}

fn parse_args_text(rest: &str) -> Vec<String> {
    if rest.is_empty() {
        return Vec::new();
    }
    if rest.starts_with('[') {
        if let Ok(items) = serde_json::from_str::<Vec<String>>(rest) {
            return items;
        }
    }
    rest.split_whitespace().map(str::to_owned).collect()
}

fn parse_get_output(output: &CommandOutput) -> Result<Option<(String, Vec<String>)>, AdapterError> {
    let trimmed = output.stdout.trim();
    if let Ok(serde_json::Value::Object(object)) =
        serde_json::from_str::<serde_json::Value>(trimmed)
    {
        if let Some(command) = object.get("command").and_then(serde_json::Value::as_str) {
            return Ok(Some((
                command.to_owned(),
                parse_args_value(object.get("args")),
            )));
        }
    }
    let mut command: Option<String> = None;
    let mut args: Option<Vec<String>> = None;
    for line in output.stdout.lines() {
        let line = line.trim();
        if let Some(rest) = strip_prefix_ignoring_ascii_case(line, "command:") {
            command = Some(rest.trim().trim_matches('"').to_owned());
        } else if let Some(rest) = strip_prefix_ignoring_ascii_case(line, "args:") {
            args = Some(parse_args_text(rest.trim()));
        }
    }
    if let Some(command) = command {
        return Ok(Some((command, args.unwrap_or_default())));
    }
    let combined = format!(
        "{} {}",
        output.stdout.to_lowercase(),
        output.stderr.to_lowercase()
    );
    if combined.contains("no mcp server")
        || combined.contains("not found")
        || combined.contains("does not exist")
    {
        return Ok(None);
    }
    if output.success && trimmed.is_empty() {
        return Ok(None);
    }
    if !output.success {
        return Err(AdapterError::Refused {
            reason: format!("claude mcp get failed: {}", output.stderr.trim()),
        });
    }
    Err(AdapterError::Refused {
        reason: format!("claude mcp get returned an unrecognized result: {trimmed}"),
    })
}

fn classify(command: &str, args: &[String]) -> (Ownership, Option<String>) {
    let ownership = classify_entry(true, command, args);
    let diff = if ownership == Ownership::Conflict {
        Some(safari_conflict(AgentId::ClaudeCode, command, args).diff)
    } else {
        None
    };
    (ownership, diff)
}

/// Resolve the existing Claude Code entry.
///
/// # Errors
///
/// Return [`AdapterError::MissingCli`] when `claude` is not on PATH and a
/// typed refusal for another CLI failure.
pub fn resolve(host: &AgentHost) -> Result<Resolution, AdapterError> {
    let program = cli_path(host).ok_or(AdapterError::MissingCli)?;
    let output = host.runner().run(get_spec(&program))?;
    match parse_get_output(&output)? {
        None => Ok(Resolution::new(Ownership::Absent, None, host.claude_dir())),
        Some((command, args)) => {
            let (ownership, diff) = classify(&command, &args);
            Ok(Resolution::new(ownership, diff, host.claude_dir()))
        }
    }
}

/// Enable the entry through the CLI and verify it reads back equivalent.
///
/// # Errors
///
/// Return the adapter refusal when the CLI is missing, conflicts or fails.
pub fn enable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let program = cli_path(host).ok_or(AdapterError::MissingCli)?;
    let path = host.claude_dir();
    let output = host.runner().run(get_spec(&program))?;
    match parse_get_output(&output)? {
        None => {
            let added = host.runner().run(add_spec(&program))?;
            if !added.success {
                return Err(AdapterError::Refused {
                    reason: format!("claude mcp add failed: {}", added.stderr.trim()),
                });
            }
            verify_added(host, &program)?;
            let id = journal::record_entry(
                host.state_root(),
                AgentId::ClaudeCode,
                &path,
                Outcome::Written,
                &entry_hash(),
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::ClaudeCode,
                path,
                outcome: Outcome::Written,
                journal_id: Some(id),
            })
        }
        Some((command, args)) => {
            let (ownership, diff) = classify(&command, &args);
            if ownership == Ownership::Conflict {
                let diff = diff.unwrap_or_default();
                journal::record_conflict(host.state_root(), AgentId::ClaudeCode, &path, timestamp)?;
                return Err(AdapterError::Conflict(cu_core::agentconfig::Conflict::new(
                    AgentId::ClaudeCode,
                    diff,
                )));
            }
            let id = journal::record_entry(
                host.state_root(),
                AgentId::ClaudeCode,
                &path,
                Outcome::AlreadyEquivalent,
                &entry_hash(),
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::ClaudeCode,
                path,
                outcome: Outcome::AlreadyEquivalent,
                journal_id: Some(id),
            })
        }
    }
}

fn verify_added(host: &AgentHost, program: &Path) -> Result<(), AdapterError> {
    let output = host.runner().run(get_spec(program))?;
    match parse_get_output(&output)? {
        Some((command, args)) if classify_entry(true, &command, &args) == Ownership::Equivalent => {
            Ok(())
        }
        _ => Err(AdapterError::Refused {
            reason: "claude did not report the added safari-mcp entry".to_owned(),
        }),
    }
}

/// Disable the entry only when `get` matches what Anton-CU wrote.
///
/// # Errors
///
/// Return the adapter refusal when the CLI is missing, conflicts or fails.
pub fn disable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let program = cli_path(host).ok_or(AdapterError::MissingCli)?;
    let path = host.claude_dir();
    let output = host.runner().run(get_spec(&program))?;
    match parse_get_output(&output)? {
        None => {
            let id = journal::record_entry(
                host.state_root(),
                AgentId::ClaudeCode,
                &path,
                Outcome::SkippedAbsent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::ClaudeCode,
                path,
                outcome: Outcome::SkippedAbsent,
                journal_id: Some(id),
            })
        }
        Some((command, args)) => {
            let (ownership, diff) = classify(&command, &args);
            match ownership {
                Ownership::Equivalent => {
                    let removed = host.runner().run(remove_spec(&program))?;
                    if !removed.success {
                        return Err(AdapterError::Refused {
                            reason: format!("claude mcp remove failed: {}", removed.stderr.trim()),
                        });
                    }
                    let id = journal::record_entry(
                        host.state_root(),
                        AgentId::ClaudeCode,
                        &path,
                        Outcome::Removed,
                        "",
                        timestamp,
                    )?;
                    Ok(ApplyResult {
                        agent: AgentId::ClaudeCode,
                        path,
                        outcome: Outcome::Removed,
                        journal_id: Some(id),
                    })
                }
                Ownership::Conflict => {
                    let diff = diff.unwrap_or_default();
                    journal::record_conflict(
                        host.state_root(),
                        AgentId::ClaudeCode,
                        &path,
                        timestamp,
                    )?;
                    Err(AdapterError::Conflict(cu_core::agentconfig::Conflict::new(
                        AgentId::ClaudeCode,
                        diff,
                    )))
                }
                Ownership::Absent => Ok(ApplyResult {
                    agent: AgentId::ClaudeCode,
                    path,
                    outcome: Outcome::SkippedAbsent,
                    journal_id: None,
                }),
            }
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
