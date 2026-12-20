// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for agent detection, ownership resolution, the four adapters
//! and the journal/rollback/conflict contract (RT107-RT112, RT114).

use std::collections::{BTreeMap, VecDeque};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::agentconfig::{
    AdapterError, AgentId, Conflict, Outcome, Ownership, SAFARIDRIVER_PATH,
};
use mockall::predicate::eq;

use super::claude_code;
use super::codex;
use super::detect::{
    AgentHost, CommandOutput, CommandRunner, CommandSpec, MockCommandRunner, SystemRunner,
    apply_agent, check_trusted_dir, check_trusted_file, detect_and_resolve, find_on_path,
};
use super::gemini;
use super::journal::{self, JournalError, write_verified_atomic};
use super::kimi_code;

fn real_uid() -> u32 {
    crate::ffi::current_uid()
}

fn empty_runner() -> Arc<dyn CommandRunner + Send + Sync> {
    Arc::new(MockCommandRunner::new())
}

fn host_in(
    home: &Path,
    state_root: &Path,
    env: &[(&str, &str)],
    runner: Arc<dyn CommandRunner + Send + Sync>,
) -> AgentHost {
    let map: BTreeMap<String, String> = env
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    AgentHost::synthetic(home, state_root, map, real_uid(), runner)
}

fn host_with_runner(
    home: &Path,
    state_root: &Path,
    env: &[(&str, &str)],
    runner: Arc<dyn CommandRunner + Send + Sync>,
) -> AgentHost {
    host_in(home, state_root, env, runner)
}

fn state_root_for(root: &Path) -> PathBuf {
    root.join("AntonCU")
}

fn make_executable(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, b"#!/bin/sh\nexit 0\n")?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

fn output(success: bool, stdout: &str, stderr: &str) -> Result<CommandOutput, AdapterError> {
    Ok(CommandOutput {
        success,
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    })
}

fn claude_text(command: &str, args: &str) -> String {
    format!("safari-mcp:\n  Scope: User config\n  Command: {command}\n  Args: {args}\n")
}

fn claude_absent() -> Result<CommandOutput, AdapterError> {
    output(false, "", "No MCP server named safari-mcp")
}

fn claude_equivalent() -> Result<CommandOutput, AdapterError> {
    output(true, &claude_text("/usr/bin/safaridriver", "--mcp"), "")
}

fn claude_conflict() -> Result<CommandOutput, AdapterError> {
    output(true, &claude_text("/usr/bin/other", "--other"), "")
}

#[test]
fn detect_and_resolve_detects_three_signals_and_kimi() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: synthetic homes for all four documented signals.
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = state_root_for(temp.path());
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    std::fs::create_dir_all(home.join(".claude"))?;
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(home.join(".codex/config.toml"), "# empty\n")?;
    std::fs::create_dir_all(home.join(".gemini"))?;
    std::fs::write(home.join(".gemini/settings.json"), "{}\n")?;
    let kimi_home = temp.path().join("kimi-home");
    make_executable(&kimi_home.join("bin/kimi"))?;
    let path_value = bin.display().to_string();
    let kimi_value = kimi_home.display().to_string();

    let claude_get = CommandSpec {
        program: bin.join("claude"),
        args: vec!["mcp".to_owned(), "get".to_owned(), "safari-mcp".to_owned()],
    };
    let kimi_version = CommandSpec {
        program: kimi_home.join("bin/kimi"),
        args: vec!["--version".to_owned()],
    };
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(claude_get))
        .times(1)
        .returning(|_| claude_absent());
    runner
        .expect_run()
        .with(eq(kimi_version))
        .times(1)
        .returning(|_| output(true, "kimi 1.2.3", ""));
    let runner: Arc<dyn CommandRunner + Send + Sync> = Arc::new(runner);
    let host = host_with_runner(
        &home,
        &state_root,
        &[("PATH", &path_value), ("KIMI_CODE_HOME", &kimi_value)],
        runner,
    );

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    let agents: Vec<AgentId> = report.agents.iter().map(|entry| entry.agent).collect();
    assert_eq!(agents, AgentId::ALL);
    for entry in &report.agents {
        assert_eq!(entry.ownership, Ownership::Absent);
        assert!(!entry.owned);
        assert_eq!(entry.diff, None);
        assert_eq!(entry.error, None);
        assert_eq!(entry.adapter, entry.agent.adapter());
    }
    assert_eq!(
        report
            .get(AgentId::KimiCode)
            .map(|entry| entry.host_path.clone()),
        Some(kimi_home.join("mcp.json"))
    );
    assert_eq!(
        report
            .get(AgentId::ClaudeCode)
            .map(|entry| entry.host_path.clone()),
        Some(home.join(".claude"))
    );
    Ok(())
}

#[test]
fn absent_host_is_skipped() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    assert!(report.is_empty());
    assert_eq!(std::fs::read_dir(&home)?.count(), 0);
    assert!(!state_root.exists());
    Ok(())
}

#[test]
fn differing_user_entry_is_conflict() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = br#"{"mcpServers":{"safari-mcp":{"command":"/usr/bin/other","args":["x"]}}}"#;
    std::fs::write(&settings, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let report = detect_and_resolve(&host);
    let enable = gemini::enable(&host, 42);

    // Assert
    let gemini_entry = report
        .get(AgentId::Gemini)
        .ok_or("gemini must be detected")?;
    assert_eq!(gemini_entry.ownership, Ownership::Conflict);
    assert!(!gemini_entry.owned);
    assert!(
        gemini_entry
            .diff
            .as_deref()
            .is_some_and(|diff| diff.contains("/usr/bin/other"))
    );
    assert!(matches!(enable, Err(AdapterError::Conflict(_))));
    assert_eq!(std::fs::read(&settings)?, original);
    Ok(())
}

#[test]
fn kimi_app_npm_and_kimicu_are_not_signals() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join("Applications/Kimi.app/Contents/MacOS"))?;
    std::fs::write(
        home.join("Applications/Kimi.app/Contents/MacOS/Kimi"),
        b"app",
    )?;
    std::fs::create_dir_all(home.join("Applications/KimiCU.app"))?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("kimi-code"))?;
    let path_value = bin.display().to_string();
    let kimi_home = temp.path().join("empty-kimi-home");
    std::fs::create_dir_all(&kimi_home)?;
    let kimi_value = kimi_home.display().to_string();
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value), ("KIMI_CODE_HOME", &kimi_value)],
        empty_runner(),
    );

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    assert_eq!(report.get(AgentId::KimiCode), None);
    Ok(())
}

#[test]
fn kimi_path_binary_is_confirmed_by_version() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("kimi"))?;
    let path_value = bin.display().to_string();
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(CommandSpec {
            program: bin.join("kimi"),
            args: vec!["--version".to_owned()],
        }))
        .times(1)
        .returning(|_| output(true, "kimi 1.0.0", ""));
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value)],
        Arc::new(runner),
    );

    // Act
    let path = kimi_code::detect(&host);

    // Assert
    assert_eq!(path, Some(home.join(".kimi-code/mcp.json")));
    Ok(())
}

#[test]
fn kimi_path_binary_with_failed_version_is_not_detected() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("kimi"))?;
    let path_value = bin.display().to_string();
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(CommandSpec {
            program: bin.join("kimi"),
            args: vec!["--version".to_owned()],
        }))
        .times(1)
        .returning(|_| output(false, "", "boom"));
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value)],
        Arc::new(runner),
    );

    // Act
    let path = kimi_code::detect(&host);

    // Assert
    assert_eq!(path, None);
    Ok(())
}

#[test]
fn detect_and_resolve_marks_missing_claude_cli_copy_only() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    let claude = report
        .get(AgentId::ClaudeCode)
        .ok_or("claude host must be detected")?;
    assert!(claude.copy_only);
    assert_eq!(claude.ownership, Ownership::Absent);
    assert_eq!(
        claude.error.as_deref(),
        Some("the agent CLI is not on PATH")
    );
    Ok(())
}

#[test]
fn detect_and_resolve_reports_untrusted_gemini_folder_as_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".gemini");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("settings.json"), "{}\n")?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777))?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    let gemini = report
        .get(AgentId::Gemini)
        .ok_or("gemini host must be detected")?;
    assert_eq!(
        gemini.error.as_deref(),
        Some(
            format!(
                "the config folder is untrusted: {} is group or world writable",
                dir.display()
            )
            .as_str()
        )
    );
    assert_eq!(gemini.ownership, Ownership::Absent);
    Ok(())
}

#[test]
fn claude_adds_scope_user_entry() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    let path_value = bin.display().to_string();
    let state_root = state_root_for(temp.path());
    let program = bin.join("claude");
    let get_spec = CommandSpec {
        program: program.clone(),
        args: vec!["mcp".to_owned(), "get".to_owned(), "safari-mcp".to_owned()],
    };
    let add_spec = CommandSpec {
        program: program.clone(),
        args: vec![
            "mcp".to_owned(),
            "add".to_owned(),
            "--scope".to_owned(),
            "user".to_owned(),
            "safari-mcp".to_owned(),
            "--".to_owned(),
            SAFARIDRIVER_PATH.to_owned(),
            "--mcp".to_owned(),
        ],
    };
    let replies = Arc::new(Mutex::new(VecDeque::from([
        claude_absent(),
        claude_equivalent(),
    ])));
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(get_spec))
        .times(2)
        .returning(move |_| replies.lock().expect("lock").pop_front().expect("reply"));
    runner
        .expect_run()
        .with(eq(add_spec))
        .times(1)
        .returning(|_| output(true, "added", ""));
    let host = host_with_runner(
        &home,
        &state_root,
        &[("PATH", &path_value)],
        Arc::new(runner),
    );

    // Act
    let result = claude_code::enable(&host, 101);

    // Assert
    let apply = result?;
    assert_eq!(apply.agent, AgentId::ClaudeCode);
    assert_eq!(apply.outcome, Outcome::Written);
    let journal_path = journal::journal_path(&state_root);
    assert_eq!(
        std::fs::metadata(&journal_path)?.permissions().mode() & 0o777,
        0o600
    );
    let text = std::fs::read_to_string(&journal_path)?;
    assert!(text.contains("claude_code"));
    assert!(text.contains("written"));
    Ok(())
}

#[test]
fn claude_removes_only_equivalent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    let path_value = bin.display().to_string();
    let state_root = state_root_for(temp.path());
    let program = bin.join("claude");
    let get_spec = CommandSpec {
        program: program.clone(),
        args: vec!["mcp".to_owned(), "get".to_owned(), "safari-mcp".to_owned()],
    };
    let remove_spec = CommandSpec {
        program: program.clone(),
        args: vec![
            "mcp".to_owned(),
            "remove".to_owned(),
            "--scope".to_owned(),
            "user".to_owned(),
            "safari-mcp".to_owned(),
        ],
    };
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(get_spec))
        .times(1)
        .returning(|_| claude_equivalent());
    runner
        .expect_run()
        .with(eq(remove_spec))
        .times(1)
        .returning(|_| output(true, "removed", ""));
    let host = host_with_runner(
        &home,
        &state_root,
        &[("PATH", &path_value)],
        Arc::new(runner),
    );

    // Act
    let result = claude_code::disable(&host, 102);

    // Assert
    let apply = result?;
    assert_eq!(apply.outcome, Outcome::Removed);
    Ok(())
}

#[test]
fn claude_differing_entry_is_conflict_and_never_removed() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    let path_value = bin.display().to_string();
    let state_root = state_root_for(temp.path());
    let get_spec = CommandSpec {
        program: bin.join("claude"),
        args: vec!["mcp".to_owned(), "get".to_owned(), "safari-mcp".to_owned()],
    };
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(get_spec))
        .times(1)
        .returning(|_| claude_conflict());
    let host = host_with_runner(
        &home,
        &state_root,
        &[("PATH", &path_value)],
        Arc::new(runner),
    );

    // Act
    let result = claude_code::disable(&host, 103);

    // Assert
    let Err(AdapterError::Conflict(conflict)) = result else {
        return Err("expected a conflict".into());
    };
    assert_eq!(conflict.agent, AgentId::ClaudeCode);
    assert!(conflict.diff.contains("/usr/bin/other"));
    Ok(())
}

#[test]
fn claude_missing_cli_reports_and_stays_copy_only() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = claude_code::enable(&host, 104);

    // Assert
    assert_eq!(result, Err(AdapterError::MissingCli));
    Ok(())
}

#[test]
fn codex_preserves_unrelated_content() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let original = "# top comment\nmodel = \"gpt-5\"  # keep inline\n\n[other]\nkey = \"value\"\n";
    std::fs::write(&config, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = codex::enable(&host, 201);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&config)?;
    assert!(text.contains("# top comment"));
    assert!(text.contains("model = \"gpt-5\"  # keep inline"));
    assert!(text.contains("[other]"));
    assert!(text.contains("key = \"value\""));
    assert!(text.contains("[mcp_servers.safari-mcp]"));
    assert!(text.contains("command = \"/usr/bin/safaridriver\""));
    assert!(text.contains("args = [\"--mcp\"]"));
    let backup_dir = journal::backup_dir(&state_root);
    assert_eq!(
        std::fs::read_dir(&backup_dir)?.count(),
        1,
        "the existing config is backed up"
    );
    Ok(())
}

#[test]
fn codex_enabled_false_is_soft_off() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let original = "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\n\n[other]\nx = 1\n";
    std::fs::write(&config, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = codex::disable(&host, 202);

    // Assert
    assert_eq!(result?.outcome, Outcome::Removed);
    let text = std::fs::read_to_string(&config)?;
    assert!(text.contains("[mcp_servers.safari-mcp]"));
    assert!(text.contains("enabled = false"));
    assert!(text.contains("[other]"));
    assert!(text.contains("x = 1"));
    Ok(())
}

#[test]
fn codex_removes_table_only_when_ours() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let ours = "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\n\n[other]\nx = 1\n";
    std::fs::write(&config, ours)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let removed = codex::remove_entry(&host, 203);

    // Assert
    assert_eq!(removed?.outcome, Outcome::Removed);
    let text = std::fs::read_to_string(&config)?;
    assert!(!text.contains("safari-mcp"));
    assert!(text.contains("[other]"));
    assert!(text.contains("x = 1"));
    Ok(())
}

#[test]
fn codex_conflict_is_refused_with_diff_and_file_untouched() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let original = "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/other\"\nargs = [\"--other\"]\n";
    std::fs::write(&config, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = codex::remove_entry(&host, 204);

    // Assert
    let Err(AdapterError::Conflict(conflict)) = result else {
        return Err("expected a conflict".into());
    };
    assert!(conflict.diff.contains("/usr/bin/other"));
    assert_eq!(std::fs::read(&config)?, original.as_bytes());
    Ok(())
}

#[test]
fn codex_unparsable_toml_is_refused_without_rewrite() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    std::fs::write(&config, "not = [valid")?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = codex::enable(&host, 205);

    // Assert
    assert!(matches!(result, Err(AdapterError::Unparsable { .. })));
    assert_eq!(std::fs::read_to_string(&config)?, "not = [valid");
    Ok(())
}

#[test]
fn gemini_preserves_comments() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = "{\n  // keep this line comment\n  \"theme\": \"dark\",\n  /* block comment */\n  \"mcpServers\": {\n    \"sibling\": {\"command\": \"/bin/sib\"}\n  }\n}\n";
    std::fs::write(&settings, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = gemini::enable(&host, 301);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&settings)?;
    assert!(text.contains("// keep this line comment"));
    assert!(text.contains("/* block comment */"));
    assert!(text.contains("\"theme\": \"dark\""));
    assert!(text.contains("\"sibling\""));
    assert!(text.contains("\"safari-mcp\""));
    assert!(text.contains("\"command\":\"/usr/bin/safaridriver\""));
    assert_eq!(
        gemini::resolve(&host)?.ownership,
        Ownership::Equivalent,
        "the edited file parses back as our entry"
    );
    Ok(())
}

#[test]
fn gemini_emits_no_type_field() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = gemini::enable(&host, 302);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&settings)?)?;
    let entry = &value["mcpServers"]["safari-mcp"];
    assert_eq!(
        entry,
        &serde_json::json!({
            "command": "/usr/bin/safaridriver",
            "args": ["--mcp"],
        })
    );
    assert_eq!(entry.get("type"), None);
    Ok(())
}

#[test]
fn gemini_refuses_untrusted_folder_without_partial_write() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let real = home.join("real-gemini");
    std::fs::create_dir_all(&real)?;
    let settings = real.join("settings.json");
    let original = b"{\"theme\":\"dark\"}";
    std::fs::write(&settings, original)?;
    std::os::unix::fs::symlink(&real, home.join(".gemini"))?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = gemini::enable(&host, 303);

    // Assert
    assert!(matches!(result, Err(AdapterError::Untrusted { .. })));
    assert_eq!(std::fs::read(&settings)?, original);
    assert!(!state_root.exists());
    Ok(())
}

#[test]
fn gemini_refuses_group_world_writable_folder() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".gemini");
    std::fs::create_dir_all(&dir)?;
    let settings = dir.join("settings.json");
    std::fs::write(&settings, b"{}")?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o775))?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = gemini::enable(&host, 304);

    // Assert
    assert!(matches!(result, Err(AdapterError::Untrusted { .. })));
    assert_eq!(std::fs::read(&settings)?, b"{}");
    Ok(())
}

#[test]
fn gemini_refuses_foreign_owner_folder() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".gemini");
    std::fs::create_dir_all(&dir)?;
    let settings = dir.join("settings.json");
    std::fs::write(&settings, b"{}")?;
    let uid = real_uid().wrapping_add(1);
    let map = BTreeMap::from([("PATH".to_owned(), String::new())]);
    let host = AgentHost::synthetic(&home, state_root_for(temp.path()), map, uid, empty_runner());

    // Act
    let result = gemini::enable(&host, 305);

    // Assert
    assert!(matches!(result, Err(AdapterError::Untrusted { .. })));
    assert_eq!(std::fs::read(&settings)?, b"{}");
    Ok(())
}

#[test]
fn gemini_refuses_unparsable_jsonc() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = b"{\"theme\": \"dark\",";
    std::fs::write(&settings, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = gemini::enable(&host, 306);

    // Assert
    assert!(matches!(result, Err(AdapterError::Unparsable { .. })));
    assert_eq!(std::fs::read(&settings)?, original);
    Ok(())
}

#[test]
fn gemini_disable_removes_only_ours_and_keeps_siblings() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = "{\n  \"mcpServers\": {\n    \"sibling\": {\"command\": \"/bin/sib\"},\n    \"safari-mcp\": {\"command\": \"/usr/bin/safaridriver\", \"args\": [\"--mcp\"]}\n  }\n}\n";
    std::fs::write(&settings, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = gemini::disable(&host, 307);

    // Assert
    assert_eq!(result?.outcome, Outcome::Removed);
    let text = std::fs::read_to_string(&settings)?;
    assert!(!text.contains("safari-mcp"));
    assert!(text.contains("\"sibling\""));
    let value: serde_json::Value = serde_json::from_str(&text)?;
    assert_eq!(
        value["mcpServers"]["sibling"]["command"],
        serde_json::json!("/bin/sib")
    );
    Ok(())
}

#[test]
fn gemini_disable_refuses_conflicting_entry() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original =
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/other\",\"args\":[\"x\"]}}}";
    std::fs::write(&settings, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = gemini::disable(&host, 308);

    // Assert
    assert!(matches!(result, Err(AdapterError::Conflict(_))));
    assert_eq!(std::fs::read_to_string(&settings)?, original);
    Ok(())
}

#[test]
fn kimi_writes_only_kimi_home_or_default() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".kimi-code"))?;
    let custom = temp.path().join("custom-kimi");
    std::fs::create_dir_all(&custom)?;
    let custom_value = custom.display().to_string();
    let state_root = state_root_for(temp.path());
    let host = host_in(
        &home,
        &state_root,
        &[("PATH", ""), ("KIMI_CODE_HOME", &custom_value)],
        empty_runner(),
    );

    // Act
    let result = kimi_code::enable(&host, 401);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let custom_file = custom.join("mcp.json");
    assert!(custom_file.is_file());
    assert!(!home.join(".kimi-code/mcp.json").exists());
    assert!(!home.join(".kimi-code/mcp.json").is_symlink());
    assert!(!home.join(".mcp.json").exists());
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&custom_file)?)?;
    assert_eq!(
        value["mcpServers"]["safari-mcp"]["command"],
        "/usr/bin/safaridriver"
    );
    let mode = std::fs::metadata(&custom_file)?.permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn kimi_defaults_to_home_kimi_code() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = kimi_code::enable(&host, 402);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    assert!(home.join(".kimi-code/mcp.json").is_file());
    Ok(())
}

#[test]
fn kimi_preserves_sibling_servers() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let original = "{\n  \"theme\": \"dark\",\n  \"mcpServers\": {\n    \"other\": {\"command\": \"/bin/other\", \"args\": [\"x\"]},\n    \"second\": {\"command\": \"/bin/second\"}\n  }\n}\n";
    std::fs::write(&config, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = kimi_code::enable(&host, 403);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&config)?)?;
    assert_eq!(value["theme"], serde_json::json!("dark"));
    assert_eq!(
        value["mcpServers"]["other"]["command"],
        serde_json::json!("/bin/other")
    );
    assert_eq!(
        value["mcpServers"]["second"]["command"],
        serde_json::json!("/bin/second")
    );
    let entry = &value["mcpServers"]["safari-mcp"];
    assert_eq!(
        entry,
        &serde_json::json!({"command": "/usr/bin/safaridriver", "args": ["--mcp"]})
    );
    assert_eq!(entry.get("type"), None);
    assert_eq!(entry.get("transport"), None);
    Ok(())
}

#[test]
fn kimi_refuses_unparsable_or_untrusted() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let bom = b"\xEF\xBB\xBF{\"mcpServers\":{}}";
    std::fs::write(&config, bom)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = kimi_code::enable(&host, 404);

    // Assert
    assert!(matches!(result, Err(AdapterError::Unparsable { .. })));
    assert_eq!(std::fs::read(&config)?, bom);
    Ok(())
}

#[test]
fn kimi_refuses_comments_trailing_comma_and_untrusted_dir() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let commented = b"{\n // comment\n \"mcpServers\": {}\n}";
    std::fs::write(&config, commented)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let comment_result = kimi_code::enable(&host, 405);
    std::fs::write(&config, b"{\"mcpServers\":{},}")?;
    let trailing_result = kimi_code::enable(&host, 406);
    std::fs::write(&config, b"{\"mcpServers\":{}}")?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777))?;
    let untrusted_result = kimi_code::enable(&host, 407);

    // Assert
    assert!(matches!(
        comment_result,
        Err(AdapterError::Unparsable { .. })
    ));
    assert!(matches!(
        trailing_result,
        Err(AdapterError::Unparsable { .. })
    ));
    assert!(matches!(
        untrusted_result,
        Err(AdapterError::Untrusted { .. })
    ));
    assert_eq!(std::fs::read(&config)?, b"{\"mcpServers\":{}}");
    Ok(())
}

#[test]
fn kimi_disable_removes_only_ours_and_refuses_conflict() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let original = "{\"mcpServers\":{\"sibling\":{\"command\":\"/bin/sib\"},\"safari-mcp\":{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}}}";
    std::fs::write(&config, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let removed = kimi_code::disable(&host, 408);
    std::fs::write(
        &config,
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/other\",\"args\":[\"x\"]}}}",
    )?;
    let conflict = kimi_code::disable(&host, 409);

    // Assert
    assert_eq!(removed?.outcome, Outcome::Removed);
    assert!(matches!(conflict, Err(AdapterError::Conflict(_))));
    let text = std::fs::read_to_string(&config)?;
    assert!(text.contains("/usr/bin/other"));
    Ok(())
}

#[test]
fn journal_rollback_conflict() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let target = temp.path().join("config.json");
    let original = b"{\"theme\":\"dark\"}";
    std::fs::write(&target, original)?;

    // Act: a forced read-back mismatch rolls back byte-for-byte.
    let result = write_verified_atomic(
        &target,
        b"{\"theme\":\"light\"}",
        0o600,
        &state_root,
        500,
        &|_| Ok(b"corrupt".to_vec()),
    );

    // Assert
    assert_eq!(result, Err(JournalError::VerifyMismatch));
    assert_eq!(std::fs::read(&target)?, original);

    // A fresh target with a mismatch is removed again.
    let fresh = temp.path().join("fresh.json");
    let fresh_result = write_verified_atomic(&fresh, b"new", 0o600, &state_root, 501, &|_| {
        Ok(b"wrong".to_vec())
    });
    assert_eq!(fresh_result, Err(JournalError::VerifyMismatch));
    assert!(!fresh.exists());
    Ok(())
}

#[test]
fn journal_is_0600_with_no_secrets() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    std::fs::write(&config, "{\"mcpServers\":{}}")?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = kimi_code::enable(&host, 600);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    let journal_path = journal::journal_path(&state_root);
    let mode = std::fs::metadata(&journal_path)?.permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let text = std::fs::read_to_string(&journal_path)?;
    assert!(!text.contains("token"));
    assert!(!text.contains("/usr/bin/safaridriver"));
    let decoded = cu_core::agentconfig::decode_journal(text.as_bytes())?;
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].outcome, "written");
    assert!(!decoded.entries[0].written_hash.is_empty());
    Ok(())
}

#[test]
fn removal_touches_only_an_entry_that_matches() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let original =
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/other\",\"args\":[\"x\"]}}}";
    std::fs::write(&config, original)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let result = kimi_code::disable(&host, 601);

    // Assert
    assert!(matches!(result, Err(AdapterError::Conflict(_))));
    assert_eq!(std::fs::read_to_string(&config)?, original);
    let journal_path = journal::journal_path(&state_root);
    if journal_path.exists() {
        let text = std::fs::read_to_string(&journal_path)?;
        assert!(!text.contains("/usr/bin/other"));
    }
    Ok(())
}

#[test]
fn detection_never_writes_on_q12_copy_only_switches() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(home.join(".codex/config.toml"), "# keep\n")?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let report = detect_and_resolve(&host);

    // Assert
    assert_eq!(report.agents.len(), 1);
    assert!(!state_root.exists());
    assert_eq!(
        std::fs::read_to_string(home.join(".codex/config.toml"))?,
        "# keep\n"
    );
    Ok(())
}

#[test]
fn apply_agent_dispatches_each_adapter_and_skips_absent() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );

    // Act
    let result = apply_agent(AgentId::KimiCode, &host, true, 700);

    // Assert
    assert_eq!(result?.outcome, Outcome::Written);
    assert!(home.join(".kimi-code/mcp.json").is_file());
    Ok(())
}

#[test]
fn system_runner_reports_success_failure_and_missing() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let runner = SystemRunner::default();

    // Act
    let ok = runner.run(CommandSpec {
        program: PathBuf::from("/usr/bin/true"),
        args: Vec::new(),
    })?;
    let fail = runner.run(CommandSpec {
        program: PathBuf::from("/usr/bin/false"),
        args: Vec::new(),
    })?;
    let missing = runner.run(CommandSpec {
        program: PathBuf::from("/nonexistent/anton-cu-test-binary"),
        args: Vec::new(),
    });

    // Assert
    assert!(ok.success);
    assert!(!fail.success);
    assert_eq!(missing, Err(AdapterError::MissingCli));
    Ok(())
}

#[test]
fn trust_helpers_reject_symlinks_foreign_owners_and_writable_modes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("dir");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("file");
    std::fs::write(&file, b"x")?;
    let link = temp.path().join("link");
    std::os::unix::fs::symlink(&dir, &link)?;
    let uid = real_uid();

    // Act and assert
    assert_eq!(check_trusted_dir(&dir, uid), Ok(()));
    assert_eq!(check_trusted_file(&file, uid), Ok(()));
    assert_eq!(check_trusted_dir(&temp.path().join("absent"), uid), Ok(()));
    assert_eq!(check_trusted_file(&temp.path().join("absent"), uid), Ok(()));
    assert!(matches!(
        check_trusted_dir(&link, uid),
        Err(AdapterError::Untrusted { .. })
    ));
    assert!(matches!(
        check_trusted_dir(&dir, uid.wrapping_add(1)),
        Err(AdapterError::Untrusted { .. })
    ));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777))?;
    assert!(matches!(
        check_trusted_dir(&dir, uid),
        Err(AdapterError::Untrusted { .. })
    ));
    assert!(matches!(
        check_trusted_file(&dir, uid),
        Err(AdapterError::Untrusted { .. })
    ));
    Ok(())
}

#[test]
fn find_on_path_skips_empty_segments_and_non_executables() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let bin = temp.path().join("bin");
    std::fs::create_dir_all(&bin)?;
    let plain = bin.join("plain");
    std::fs::write(&plain, b"x")?;
    make_executable(&bin.join("tool"))?;
    let path_value = format!("::{}:", bin.display());
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value)],
        empty_runner(),
    );

    // Act
    let found = find_on_path(&host, "tool");
    let plain_found = find_on_path(&host, "plain");
    let missing = find_on_path(&host, "missing");

    // Assert
    assert_eq!(found, Some(bin.join("tool")));
    assert_eq!(plain_found, None);
    assert_eq!(missing, None);
    Ok(())
}

#[test]
fn adapters_report_already_equivalent_and_skipped_absent() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("mcp.json");
    let entry = "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}}}";
    std::fs::write(&config, entry)?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());

    // Act
    let already = kimi_code::enable(&host, 800)?;
    std::fs::write(&config, "{\"mcpServers\":{}}")?;
    let removed_absent = kimi_code::disable(&host, 801)?;
    let gemini_absent = gemini::disable(&host, 802)?;

    // Assert
    assert_eq!(already.outcome, Outcome::AlreadyEquivalent);
    assert_eq!(removed_absent.outcome, Outcome::SkippedAbsent);
    assert_eq!(gemini_absent.outcome, Outcome::SkippedAbsent);
    Ok(())
}

#[test]
fn conflict_helper_reports_agent_and_diff() {
    let conflict = Conflict::new(AgentId::Codex, "diff".to_owned());
    assert_eq!(conflict.agent, AgentId::Codex);
    assert_eq!(conflict.diff, "diff");
}

struct ClaudeHarness {
    host: AgentHost,
    program: PathBuf,
}

fn claude_harness(
    temp: &tempfile::TempDir,
    home: &Path,
    state_root: &Path,
    get_replies: Vec<Result<CommandOutput, AdapterError>>,
    add_reply: Option<Result<CommandOutput, AdapterError>>,
    remove_reply: Option<Result<CommandOutput, AdapterError>>,
) -> Result<ClaudeHarness, Box<dyn std::error::Error>> {
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    let path_value = bin.display().to_string();
    let program = bin.join("claude");
    let mut runner = MockCommandRunner::new();
    let get_count = get_replies.len();
    if get_count > 0 {
        let queue = Arc::new(Mutex::new(VecDeque::from(get_replies)));
        runner
            .expect_run()
            .with(eq(claude_code::get_spec(&program)))
            .times(get_count)
            .returning(move |_| queue.lock().expect("lock").pop_front().expect("reply"));
    }
    if let Some(reply) = add_reply {
        let queue = Arc::new(Mutex::new(VecDeque::from([reply])));
        runner
            .expect_run()
            .with(eq(claude_code::add_spec(&program)))
            .times(1)
            .returning(move |_| queue.lock().expect("lock").pop_front().expect("reply"));
    }
    if let Some(reply) = remove_reply {
        let queue = Arc::new(Mutex::new(VecDeque::from([reply])));
        runner
            .expect_run()
            .with(eq(claude_code::remove_spec(&program)))
            .times(1)
            .returning(move |_| queue.lock().expect("lock").pop_front().expect("reply"));
    }
    let host = host_with_runner(home, state_root, &[("PATH", &path_value)], Arc::new(runner));
    Ok(ClaudeHarness { host, program })
}

#[test]
fn claude_resolve_reads_json_object_output() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(
            true,
            "{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}",
            "",
        )],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Equivalent);
    assert!(harness.program.ends_with("claude"));
    Ok(())
}

#[test]
fn claude_resolve_reads_json_string_args() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(
            true,
            "{\"command\":\"/usr/bin/safaridriver\",\"args\":\"--mcp\"}",
            "",
        )],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Equivalent);
    Ok(())
}

#[test]
fn claude_resolve_reads_text_bracket_args() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(
            true,
            "x\nCommand: /usr/bin/safaridriver\nArgs: [\"--mcp\"]\n",
            "",
        )],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Equivalent);
    Ok(())
}

#[test]
fn claude_resolve_text_without_args_is_conflict() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(true, "Command: /usr/bin/safaridriver\n", "")],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Conflict);
    Ok(())
}

#[test]
fn claude_resolve_text_with_unparsable_args_bracket_is_conflict()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(
            true,
            "Command: /usr/bin/safaridriver\nArgs: [not-json\n",
            "",
        )],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Conflict);
    Ok(())
}

#[test]
fn claude_resolve_empty_success_is_absent() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(true, "  ", "")],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Absent);
    Ok(())
}

#[test]
fn claude_resolve_failure_not_found_is_absent() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(false, "", "server not found")],
        None,
        None,
    )?;
    let resolution = claude_code::resolve(&harness.host)?;
    assert_eq!(resolution.ownership, Ownership::Absent);
    Ok(())
}

#[test]
fn claude_resolve_failure_generic_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(false, "", "boom")],
        None,
        None,
    )?;
    assert!(matches!(
        claude_code::resolve(&harness.host),
        Err(AdapterError::Refused { .. })
    ));
    Ok(())
}

#[test]
fn claude_resolve_unrecognized_success_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![output(true, "weird output", "")],
        None,
        None,
    )?;
    assert!(matches!(
        claude_code::resolve(&harness.host),
        Err(AdapterError::Refused { .. })
    ));
    Ok(())
}

#[test]
fn claude_enable_already_equivalent_journals() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_equivalent()],
        None,
        None,
    )?;
    let apply = claude_code::enable(&harness.host, 111)?;
    assert_eq!(apply.outcome, Outcome::AlreadyEquivalent);
    Ok(())
}

#[test]
fn claude_enable_conflict_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_conflict()],
        None,
        None,
    )?;
    assert!(matches!(
        claude_code::enable(&harness.host, 112),
        Err(AdapterError::Conflict(_))
    ));
    Ok(())
}

#[test]
fn claude_enable_add_failure_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_absent()],
        Some(output(false, "", "add failed")),
        None,
    )?;
    assert!(matches!(
        claude_code::enable(&harness.host, 113),
        Err(AdapterError::Refused { .. })
    ));
    Ok(())
}

#[test]
fn claude_enable_verify_failure_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_absent(), claude_conflict()],
        Some(output(true, "added", "")),
        None,
    )?;
    assert!(matches!(
        claude_code::enable(&harness.host, 114),
        Err(AdapterError::Refused { .. })
    ));
    Ok(())
}

#[test]
fn claude_disable_absent_skips() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_absent()],
        None,
        None,
    )?;
    let apply = claude_code::disable(&harness.host, 115)?;
    assert_eq!(apply.outcome, Outcome::SkippedAbsent);
    Ok(())
}

#[test]
fn claude_disable_remove_failure_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_equivalent()],
        None,
        Some(output(false, "", "remove failed")),
    )?;
    assert!(matches!(
        claude_code::disable(&harness.host, 116),
        Err(AdapterError::Refused { .. })
    ));
    Ok(())
}

#[test]
fn claude_apply_routes_both_directions() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    let harness = claude_harness(
        &temp,
        &home,
        &state_root_for(temp.path()),
        vec![claude_equivalent()],
        None,
        Some(output(true, "removed", "")),
    )?;
    let apply = claude_code::apply(&harness.host, false, 117)?;
    assert_eq!(apply.outcome, Outcome::Removed);
    Ok(())
}

#[test]
fn codex_enable_creates_missing_config() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = codex::enable(&host, 220)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(home.join(".codex/config.toml"))?;
    assert!(text.contains("[mcp_servers.safari-mcp]"));
    Ok(())
}

#[test]
fn codex_enable_already_equivalent() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let original =
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\n";
    std::fs::write(&config, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = codex::enable(&host, 221)?;
    assert_eq!(apply.outcome, Outcome::AlreadyEquivalent);
    assert_eq!(std::fs::read_to_string(&config)?, original);
    Ok(())
}

#[test]
fn codex_enable_reenables_soft_off() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    std::fs::write(
        &config,
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\nenabled = false\n",
    )?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = codex::enable(&host, 222)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&config)?;
    assert!(text.contains("enabled = true"));
    Ok(())
}

#[test]
fn codex_enable_conflict_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let original = "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/other\"\nargs = [\"--other\"]\n";
    std::fs::write(&config, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    assert!(matches!(
        codex::enable(&host, 223),
        Err(AdapterError::Conflict(_))
    ));
    assert_eq!(std::fs::read_to_string(&config)?, original);
    Ok(())
}

#[test]
fn codex_resolve_conflict_reports_diff() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(
        home.join(".codex/config.toml"),
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/other\"\nargs = [\"--other\"]\n",
    )?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let resolution = codex::resolve(&host)?;
    assert_eq!(resolution.ownership, Ownership::Conflict);
    assert!(
        resolution
            .diff
            .as_deref()
            .is_some_and(|diff| diff.contains("/usr/bin/other"))
    );
    Ok(())
}

#[test]
fn codex_servers_and_entry_shape_errors() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    std::fs::write(&config, "mcp_servers = \"x\"\n")?;
    let not_table = codex::resolve(&host);
    std::fs::write(&config, "[mcp_servers]\nsafari-mcp = \"x\"\n")?;
    let entry = codex::resolve(&host)?;
    std::fs::write(&config, [0xff_u8, 0xfe])?;
    let utf8 = codex::resolve(&host);
    assert!(matches!(not_table, Err(AdapterError::Unparsable { .. })));
    assert_eq!(entry.ownership, Ownership::Conflict);
    assert!(matches!(utf8, Err(AdapterError::Unparsable { .. })));
    Ok(())
}

#[test]
fn codex_disable_absent_and_conflict_paths() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    let config = home.join(".codex/config.toml");
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    std::fs::write(&config, "[other]\nx = 1\n")?;
    let absent = codex::disable(&host, 224)?;
    std::fs::write(
        &config,
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/other\"\nargs = [\"--other\"]\n",
    )?;
    let conflict = codex::disable(&host, 225);
    let remove_absent = codex::remove_entry(&host, 226);
    assert_eq!(absent.outcome, Outcome::SkippedAbsent);
    assert!(matches!(conflict, Err(AdapterError::Conflict(_))));
    assert!(matches!(remove_absent, Err(AdapterError::Conflict(_))));
    Ok(())
}

#[test]
fn codex_remove_entry_absent_skips() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(home.join(".codex/config.toml"), "[other]\nx = 1\n")?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = codex::remove_entry(&host, 227)?;
    assert_eq!(apply.outcome, Outcome::SkippedAbsent);
    Ok(())
}

#[test]
fn codex_apply_routes_both_directions() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(home.join(".codex/config.toml"), "[other]\nx = 1\n")?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let written = codex::apply(&host, true, 228)?;
    let removed = codex::apply(&host, false, 229)?;
    assert_eq!(written.outcome, Outcome::Written);
    assert_eq!(removed.outcome, Outcome::Removed);
    Ok(())
}

#[test]
fn gemini_enable_inserts_into_existing_top_object() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    std::fs::write(&settings, "{\"theme\": \"dark\"}\n")?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::enable(&host, 310)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&settings)?;
    assert!(text.contains("\"theme\": \"dark\""));
    assert!(text.contains("\"mcpServers\""));
    assert_eq!(gemini::resolve(&host)?.ownership, Ownership::Equivalent);
    Ok(())
}

#[test]
fn gemini_enable_inserts_into_existing_servers() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    std::fs::write(
        &settings,
        "{\"mcpServers\": {\"sibling\": {\"command\": \"/bin/sib\"}}}\n",
    )?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::enable(&host, 311)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&settings)?;
    assert!(text.contains("\"sibling\""));
    assert!(text.contains("\"safari-mcp\""));
    assert_eq!(gemini::resolve(&host)?.ownership, Ownership::Equivalent);
    Ok(())
}

#[test]
fn gemini_enable_existing_equivalent() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}}}\n";
    std::fs::write(&settings, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::enable(&host, 312)?;
    assert_eq!(apply.outcome, Outcome::AlreadyEquivalent);
    assert_eq!(std::fs::read_to_string(&settings)?, original);
    Ok(())
}

#[test]
fn gemini_disable_existing_without_entry_skips() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    std::fs::write(home.join(".gemini/settings.json"), "{\"theme\":\"dark\"}")?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::disable(&host, 313)?;
    assert_eq!(apply.outcome, Outcome::SkippedAbsent);
    Ok(())
}

#[test]
fn gemini_entry_and_shape_errors() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    std::fs::write(&settings, "{\"mcpServers\":{\"safari-mcp\":\"x\"}}")?;
    let entry = gemini::resolve(&host)?;
    std::fs::write(&settings, "{\"mcpServers\":[]}")?;
    let servers = gemini::resolve(&host);
    std::fs::write(&settings, "[]")?;
    let root = gemini::resolve(&host);
    std::fs::write(&settings, [0xff_u8])?;
    let utf8 = gemini::resolve(&host);
    assert_eq!(entry.ownership, Ownership::Conflict);
    assert!(matches!(servers, Err(AdapterError::Unparsable { .. })));
    assert!(matches!(root, Err(AdapterError::Unparsable { .. })));
    assert!(matches!(utf8, Err(AdapterError::Unparsable { .. })));
    Ok(())
}

#[test]
fn gemini_parser_preserves_complex_jsonc() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let original = concat!(
        "{\n",
        "  // line comment\n",
        "  /* block comment */\n",
        "  \"text\": \"a\\\"b\\\\c\\/d\\b\\f\\n\\r\\t\\u0041é\",\n",
        "  \"num\": -1.5e3,\n",
        "  \"flags\": [true, false, null, [1, 2,],],\n",
        "  \"emptyObject\": {},\n",
        "  \"emptyArray\": [],\n",
        "  \"trailing\": \"ok\",\n",
        "  \"mcpServers\": {\n",
        "    \"sibling\": {\"command\": \"/bin/sib\"},\n",
        "  },\n",
        "}\n",
    );
    std::fs::write(&settings, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::enable(&host, 314)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&settings)?;
    assert!(text.contains("// line comment"));
    assert!(text.contains("/* block comment */"));
    assert!(text.contains("\"emptyObject\": {}"));
    assert_eq!(gemini::resolve(&host)?.ownership, Ownership::Equivalent);
    Ok(())
}

fn gemini_unparsable_case(content: &str) -> Result<AdapterError, Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    std::fs::write(&settings, content)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    match gemini::enable(&host, 315) {
        Err(error) => Ok(error),
        Ok(_) => Err("expected a refusal".into()),
    }
}

#[test]
fn gemini_parser_rejects_unterminated_and_invalid_tokens() -> Result<(), Box<dyn std::error::Error>>
{
    let comment = gemini_unparsable_case("{\"a\": 1 /*")?;
    let string = gemini_unparsable_case("{\"a\": \"x")?;
    let escape = gemini_unparsable_case("{\"a\": \"\\q\"}")?;
    let control = gemini_unparsable_case("{\"a\": \"a\u{1}b\"}")?;
    let unicode = gemini_unparsable_case("{\"a\": \"\\u00G1\"}")?;
    let short_unicode = gemini_unparsable_case("{\"a\": \"\\u12\"}")?;
    let number = gemini_unparsable_case("{\"a\": 1e}")?;
    let token = gemini_unparsable_case("{\"a\": }")?;
    let literal = gemini_unparsable_case("{\"a\": tru}")?;
    let trailing = gemini_unparsable_case("{} x")?;
    let key = gemini_unparsable_case("{a: 1}")?;
    let colon = gemini_unparsable_case("{\"a\" 1}")?;
    let comma = gemini_unparsable_case("{\"a\": 1 \"b\": 2}")?;
    let array = gemini_unparsable_case("[1 2]")?;
    assert!(matches!(comment, AdapterError::Unparsable { .. }));
    assert!(matches!(string, AdapterError::Unparsable { .. }));
    assert!(matches!(escape, AdapterError::Unparsable { .. }));
    assert!(matches!(control, AdapterError::Unparsable { .. }));
    assert!(matches!(unicode, AdapterError::Unparsable { .. }));
    assert!(matches!(short_unicode, AdapterError::Unparsable { .. }));
    assert!(matches!(number, AdapterError::Unparsable { .. }));
    assert!(matches!(token, AdapterError::Unparsable { .. }));
    assert!(matches!(literal, AdapterError::Unparsable { .. }));
    assert!(matches!(trailing, AdapterError::Unparsable { .. }));
    assert!(matches!(key, AdapterError::Unparsable { .. }));
    assert!(matches!(colon, AdapterError::Unparsable { .. }));
    assert!(matches!(comma, AdapterError::Unparsable { .. }));
    assert!(matches!(array, AdapterError::Unparsable { .. }));
    Ok(())
}

#[test]
fn gemini_parser_rejects_unterminated_escape_and_unicode_scalar()
-> Result<(), Box<dyn std::error::Error>> {
    let escape = gemini_unparsable_case("{\"a\": \"\\")?;
    let scalar = gemini_unparsable_case("{\"a\": \"\\uD800\"}")?;
    assert!(matches!(escape, AdapterError::Unparsable { .. }));
    assert!(matches!(scalar, AdapterError::Unparsable { .. }));
    Ok(())
}

#[test]
fn kimi_enable_conflict_refused() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".kimi-code"))?;
    let config = home.join(".kimi-code/mcp.json");
    let original =
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/other\",\"args\":[\"x\"]}}}";
    std::fs::write(&config, original)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    assert!(matches!(
        kimi_code::enable(&host, 410),
        Err(AdapterError::Conflict(_))
    ));
    assert_eq!(std::fs::read_to_string(&config)?, original);
    Ok(())
}

#[test]
fn kimi_entry_shape_errors_and_unparsable_roots() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".kimi-code"))?;
    let config = home.join(".kimi-code/mcp.json");
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    std::fs::write(&config, "{\"mcpServers\":{\"safari-mcp\":\"x\"}}")?;
    let entry = kimi_code::resolve(&host)?;
    std::fs::write(
        &config,
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":7,\"args\":7}}}",
    )?;
    let fields = kimi_code::resolve(&host)?;
    std::fs::write(&config, "{\"mcpServers\":[]}")?;
    let servers = kimi_code::resolve(&host);
    std::fs::write(&config, "[]")?;
    let root = kimi_code::resolve(&host);
    assert_eq!(entry.ownership, Ownership::Conflict);
    assert_eq!(fields.ownership, Ownership::Conflict);
    assert!(matches!(servers, Err(AdapterError::Unparsable { .. })));
    assert!(matches!(root, Err(AdapterError::Unparsable { .. })));
    Ok(())
}

#[test]
fn kimi_disable_missing_and_absent_entry_skips() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".kimi-code"))?;
    let config = home.join(".kimi-code/mcp.json");
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let missing = kimi_code::disable(&host, 411)?;
    std::fs::write(&config, "{\"mcpServers\":{}}")?;
    let absent = kimi_code::disable(&host, 412)?;
    assert_eq!(missing.outcome, Outcome::SkippedAbsent);
    assert_eq!(absent.outcome, Outcome::SkippedAbsent);
    Ok(())
}

#[test]
fn kimi_local_bin_failure_falls_back_to_path() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let kimi_home = temp.path().join("kimi-home");
    make_executable(&kimi_home.join("bin/kimi"))?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("kimi"))?;
    let path_value = bin.display().to_string();
    let kimi_value = kimi_home.display().to_string();
    let local = CommandSpec {
        program: kimi_home.join("bin/kimi"),
        args: vec!["--version".to_owned()],
    };
    let on_path = CommandSpec {
        program: bin.join("kimi"),
        args: vec!["--version".to_owned()],
    };
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(eq(local))
        .times(1)
        .returning(|_| output(false, "", "nope"));
    runner
        .expect_run()
        .with(eq(on_path))
        .times(1)
        .returning(|_| output(true, "kimi 1", ""));
    let host = host_with_runner(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value), ("KIMI_CODE_HOME", &kimi_value)],
        Arc::new(runner),
    );
    assert_eq!(kimi_code::detect(&host), Some(kimi_home.join("mcp.json")));
    Ok(())
}

#[test]
fn kimi_apply_routes_both_directions() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let written = kimi_code::apply(&host, true, 413)?;
    let removed = kimi_code::apply(&host, false, 414)?;
    assert_eq!(written.outcome, Outcome::Written);
    assert_eq!(removed.outcome, Outcome::Removed);
    Ok(())
}

#[test]
fn adapter_helpers_report_detection_and_paths() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".claude"))?;
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::create_dir_all(home.join(".gemini"))?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    assert_eq!(claude_code::detect_agent(&host), Some(home.join(".claude")));
    assert_eq!(
        codex::detect_agent(&host),
        Some(home.join(".codex/config.toml"))
    );
    assert_eq!(
        gemini::detect_agent(&host),
        Some(home.join(".gemini/settings.json"))
    );
    assert_eq!(codex::config_path(&host), home.join(".codex/config.toml"));
    assert_eq!(
        kimi_code::config_path(&host),
        home.join(".kimi-code/mcp.json")
    );
    Ok(())
}

#[test]
fn detect_helpers_cover_json_cli_and_path_signals() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    std::fs::write(home.join(".claude.json"), "{}")?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("codex"))?;
    let path_value = bin.display().to_string();
    let host = host_with_runner(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value)],
        empty_runner(),
    );
    assert_eq!(
        crate::agentconfig::detect::detect_claude(&host),
        Some(home.join(".claude.json"))
    );
    assert_eq!(
        crate::agentconfig::detect::detect_codex(&host),
        Some(home.join(".codex/config.toml"))
    );
    assert_eq!(
        crate::agentconfig::detect::agent_path(AgentId::Codex, &host),
        home.join(".codex/config.toml")
    );
    Ok(())
}

#[test]
fn detect_claude_cli_only_signal_and_host_system_fields() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let bin = temp.path().join("bin");
    make_executable(&bin.join("claude"))?;
    let path_value = bin.display().to_string();
    let host = host_with_runner(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", &path_value)],
        empty_runner(),
    );
    assert_eq!(
        crate::agentconfig::detect::detect_claude(&host),
        Some(home.join(".claude"))
    );
    let system = AgentHost::system(&home);
    assert_eq!(system.home(), home);
    assert_eq!(system.uid(), real_uid());
    assert!(system.state_root().ends_with("AntonCU"));
    let no_path = host_in(&home, &state_root_for(temp.path()), &[], empty_runner());
    assert_eq!(find_on_path(&no_path, "claude"), None);
    Ok(())
}

#[test]
fn trust_helpers_reject_wrong_file_types_and_long_paths() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("dir");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("file");
    std::fs::write(&file, b"x")?;
    let uid = real_uid();
    let too_long = temp.path().join("x".repeat(300));
    assert!(matches!(
        check_trusted_dir(&file, uid),
        Err(AdapterError::Untrusted { .. })
    ));
    assert!(matches!(
        check_trusted_file(&dir, uid),
        Err(AdapterError::Untrusted { .. })
    ));
    assert!(matches!(
        check_trusted_dir(&too_long, uid),
        Err(AdapterError::Io(_))
    ));
    assert!(matches!(
        check_trusted_file(&too_long, uid),
        Err(AdapterError::Io(_))
    ));
    Ok(())
}

#[test]
fn apply_agent_dispatches_codex_gemini_and_claude() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let codex = apply_agent(AgentId::Codex, &host, false, 701)?;
    let gemini = apply_agent(AgentId::Gemini, &host, false, 702)?;
    let claude = apply_agent(AgentId::ClaudeCode, &host, true, 703);
    assert_eq!(codex.outcome, Outcome::SkippedAbsent);
    assert_eq!(gemini.outcome, Outcome::SkippedAbsent);
    assert_eq!(claude, Err(AdapterError::MissingCli));
    Ok(())
}

#[test]
fn system_runner_reports_non_not_found_spawn_error() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let runner = SystemRunner::default();
    let result = runner.run(CommandSpec {
        program: temp.path().to_path_buf(),
        args: Vec::new(),
    });
    assert!(matches!(result, Err(AdapterError::Io(_))));
    Ok(())
}

#[test]
fn journal_errors_display_and_malformed_journal() -> Result<(), Box<dyn std::error::Error>> {
    let io = JournalError::Io(std::io::ErrorKind::PermissionDenied);
    let malformed = JournalError::Malformed;
    let mismatch = JournalError::VerifyMismatch;
    assert!(io.to_string().contains("PermissionDenied"));
    assert!(malformed.to_string().contains("malformed"));
    assert!(mismatch.to_string().contains("rolled back"));
    let converted: AdapterError = malformed.into();
    assert!(matches!(converted, AdapterError::Refused { .. }));
    let converted_io: AdapterError = io.into();
    assert_eq!(
        converted_io,
        AdapterError::Io(std::io::ErrorKind::PermissionDenied)
    );
    let converted_mismatch: AdapterError = mismatch.into();
    assert!(matches!(converted_mismatch, AdapterError::Refused { .. }));

    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    std::fs::create_dir_all(&state_root)?;
    std::fs::write(journal::journal_path(&state_root), b"not json")?;
    let result = journal::record_entry(
        &state_root,
        AgentId::Codex,
        &temp.path().join("x"),
        Outcome::Written,
        "h",
        1,
    );
    assert_eq!(result, Err(JournalError::Malformed));
    Ok(())
}

#[test]
fn plist_helpers_handle_invalid_missing_and_removed_keys() -> Result<(), Box<dyn std::error::Error>>
{
    assert_eq!(
        crate::ffi::plist_bool(b"not a plist", "AllowRemoteAutomation"),
        None
    );
    assert_eq!(
        crate::ffi::plist_bool(b"not a plist", "AllowRemoteAutomation"),
        None
    );
    assert_eq!(
        crate::ffi::plist_set_bool(Some(b"not a plist"), "Key", true),
        None
    );
    let empty = crate::ffi::plist_set_bool(None, "Other", true).ok_or("plist")?;
    assert_eq!(crate::ffi::plist_bool(&empty, "Missing"), None);
    let removed = crate::ffi::plist_remove_key(&empty, "Other").ok_or("remove")?;
    assert_eq!(crate::ffi::plist_bool(&removed, "Other"), None);
    assert_eq!(crate::ffi::plist_remove_key(b"not a plist", "Other"), None);
    Ok(())
}

#[test]
fn journal_backup_and_write_helpers_cover_error_branches() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let target = temp.path().join("target.bin");
    let backup = journal::backup_file(&target, &state_root, 1)?;
    assert_eq!(backup, None);
    std::fs::write(&target, b"old")?;
    let backup = journal::backup_file(&target, &state_root, 1)?;
    let backup_path = backup.ok_or("expected a backup path")?;
    assert!(backup_path.starts_with(journal::backup_dir(&state_root)));
    assert_eq!(std::fs::read(&backup_path)?, b"old");
    let result = write_verified_atomic(&target, b"new", 0o600, &state_root, 2, &|_| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "no",
        ))
    });
    assert_eq!(
        result,
        Err(JournalError::Io(std::io::ErrorKind::PermissionDenied))
    );
    assert_eq!(std::fs::read(&target)?, b"old");
    Ok(())
}

fn write_script(path: &Path, body: &str) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, body)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn last_journal_outcome(state_root: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(journal::journal_path(state_root))?;
    let journal = cu_core::agentconfig::decode_journal(text.as_bytes())?;
    journal
        .entries
        .last()
        .map(|entry| entry.outcome.clone())
        .ok_or_else(|| "journal has no entries".into())
}

#[test]
fn system_runner_times_out_and_kills_hanging_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("hang.sh");
    write_script(&script, "#!/bin/sh\nexec sleep 30\n")?;
    let runner = SystemRunner::with_limits(Duration::from_millis(40), 1024);
    let result = runner.run(CommandSpec {
        program: script,
        args: Vec::new(),
    });
    assert_eq!(result, Err(AdapterError::Io(std::io::ErrorKind::TimedOut)));
    Ok(())
}

#[test]
fn system_runner_caps_captured_output() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("output.sh");
    write_script(
        &script,
        "#!/bin/sh\nprintf abcdefghij\nprintf klmnopqrst >&2\nexit 0\n",
    )?;
    let runner = SystemRunner::with_limits(Duration::from_secs(5), 4);
    let output = runner.run(CommandSpec {
        program: script,
        args: Vec::new(),
    })?;
    assert!(output.success);
    assert_eq!(output.stdout, "abcd");
    assert_eq!(output.stderr, "klmn");
    Ok(())
}

#[test]
fn journal_readback_error_removes_fresh_target() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let target = temp.path().join("fresh.bin");
    let result = write_verified_atomic(&target, b"new", 0o600, &state_root, 3, &|_| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "no",
        ))
    });
    assert_eq!(
        result,
        Err(JournalError::Io(std::io::ErrorKind::PermissionDenied))
    );
    assert!(!target.exists());
    Ok(())
}

#[test]
fn journal_backups_never_overwrite_same_timestamp_names() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let source = temp.path().join("config.json");
    std::fs::write(&source, b"content")?;
    let first = journal::backup_file(&source, &state_root, 5)?.ok_or("first backup")?;
    let second = journal::backup_file(&source, &state_root, 5)?.ok_or("second backup")?;
    assert_ne!(first, second);
    assert_eq!(std::fs::read(&first)?, b"content");
    assert_eq!(std::fs::read(&second)?, b"content");
    Ok(())
}

fn parallel_backups(source: &Path, state_root: &Path) -> Result<Vec<PathBuf>, JournalError> {
    let mut handles = Vec::new();
    for _ in 0..4 {
        let source = source.to_path_buf();
        let state_root = state_root.to_path_buf();
        handles.push(std::thread::spawn(move || {
            journal::backup_file(&source, &state_root, 9)
        }));
    }
    let mut paths = Vec::new();
    for handle in handles {
        let result = handle
            .join()
            .map_err(|_| JournalError::Io(std::io::ErrorKind::Other))?;
        paths.push(result?.ok_or(JournalError::Io(std::io::ErrorKind::Other))?);
    }
    Ok(paths)
}

#[test]
fn journal_concurrent_backups_get_unique_names() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let source = temp.path().join("config.json");
    std::fs::write(&source, b"content")?;
    let paths = parallel_backups(&source, &state_root)?;
    let unique: std::collections::BTreeSet<&PathBuf> = paths.iter().collect();
    assert_eq!(paths.len(), 4);
    assert_eq!(unique.len(), 4);
    Ok(())
}

#[test]
fn journal_backup_collision_retries_a_new_sequence() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let source = temp.path().join("config.json");
    std::fs::write(&source, b"content")?;
    let directory = journal::backup_dir(&state_root);
    std::fs::create_dir_all(&directory)?;
    let preexisting = journal::backup_candidate(&directory, "config.json", 3, 42);
    std::fs::write(&preexisting, b"pristine")?;
    let chosen =
        journal::backup_file_with_sequence(&source, &state_root, 3, 42)?.ok_or("chosen backup")?;
    assert_ne!(chosen, preexisting);
    assert_eq!(std::fs::read(&chosen)?, b"content");
    assert_eq!(std::fs::read(&preexisting)?, b"pristine");
    Ok(())
}

fn plant_backup_collisions(directory: &Path, start: u64) -> Result<(), Box<dyn std::error::Error>> {
    for offset in 0..64 {
        let candidate = journal::backup_candidate(directory, "config.json", 4, start + offset);
        std::fs::write(candidate, b"taken")?;
    }
    Ok(())
}

#[test]
fn journal_backup_collision_exhaustion_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let state_root = state_root_for(temp.path());
    let source = temp.path().join("config.json");
    std::fs::write(&source, b"content")?;
    let directory = journal::backup_dir(&state_root);
    std::fs::create_dir_all(&directory)?;
    plant_backup_collisions(&directory, 1000)?;
    let result = journal::backup_file_with_sequence(&source, &state_root, 4, 1000);
    assert_eq!(
        result,
        Err(JournalError::Io(std::io::ErrorKind::AlreadyExists))
    );
    Ok(())
}

#[test]
fn journal_symlinked_temp_is_refused_and_retried() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let target = temp.path().join("target.bin");
    let victim = temp.path().join("victim.bin");
    std::fs::write(&victim, b"victim")?;
    let nonce = 777;
    let candidate = journal::temp_candidate(&target, nonce)?;
    std::os::unix::fs::symlink(&victim, &candidate)?;
    journal::write_file_atomic_with_nonce(&target, b"new-bytes", 0o600, nonce)?;
    assert_eq!(std::fs::read(&target)?, b"new-bytes");
    assert_eq!(std::fs::read(&victim)?, b"victim");
    Ok(())
}

fn plant_temp_collisions(target: &Path, start: u64) -> Result<(), Box<dyn std::error::Error>> {
    for offset in 0..64 {
        let candidate = journal::temp_candidate(target, start + offset)?;
        std::fs::write(candidate, b"taken")?;
    }
    Ok(())
}

#[test]
fn journal_temp_collision_exhaustion_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let target = temp.path().join("target.bin");
    plant_temp_collisions(&target, 2000)?;
    let result = journal::write_file_atomic_with_nonce(&target, b"data", 0o600, 2000);
    assert_eq!(
        result,
        Err(JournalError::Io(std::io::ErrorKind::AlreadyExists))
    );
    assert!(!target.exists());
    Ok(())
}

#[test]
fn journal_rejects_untrusted_state_root_and_source() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let real_root = temp.path().join("real-root");
    std::fs::create_dir_all(&real_root)?;
    let linked_root = temp.path().join("linked-root");
    std::os::unix::fs::symlink(&real_root, &linked_root)?;
    let symlink_result = journal::record_entry(
        &linked_root,
        AgentId::Codex,
        &temp.path().join("x"),
        Outcome::Written,
        "h",
        1,
    );
    let writable_root = temp.path().join("writable-root");
    std::fs::create_dir_all(&writable_root)?;
    std::fs::set_permissions(&writable_root, std::fs::Permissions::from_mode(0o777))?;
    let writable_result = journal::record_entry(
        &writable_root,
        AgentId::Codex,
        &temp.path().join("x"),
        Outcome::Written,
        "h",
        2,
    );
    let victim = temp.path().join("victim.json");
    std::fs::write(&victim, b"content")?;
    let source = temp.path().join("source.json");
    std::os::unix::fs::symlink(&victim, &source)?;
    let source_result = journal::backup_file(&source, &state_root_for(temp.path()), 3);
    assert_eq!(symlink_result, Err(JournalError::Untrusted));
    assert_eq!(writable_result, Err(JournalError::Untrusted));
    assert_eq!(source_result, Err(JournalError::Untrusted));
    Ok(())
}

#[test]
fn journal_rejects_untrusted_parent_and_target() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let real_parent = temp.path().join("real-parent");
    std::fs::create_dir_all(&real_parent)?;
    let linked_parent = temp.path().join("linked-parent");
    std::os::unix::fs::symlink(&real_parent, &linked_parent)?;
    let parent_result =
        journal::write_file_atomic_with_nonce(&linked_parent.join("file"), b"data", 0o600, 11);
    let target = temp.path().join("target.bin");
    std::fs::write(&target, b"old")?;
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o666))?;
    let target_result = journal::write_file_atomic_with_nonce(&target, b"new", 0o600, 12);
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))?;
    assert_eq!(parent_result, Err(JournalError::Untrusted));
    assert_eq!(target_result, Err(JournalError::Untrusted));
    assert_eq!(std::fs::read(&target)?, b"old");
    Ok(())
}

#[test]
fn journal_untrusted_error_display_and_conversion() {
    let error = JournalError::Untrusted;
    assert_eq!(error.to_string(), "the journal or config path is untrusted");
    let converted: AdapterError = error.into();
    assert!(matches!(converted, AdapterError::Untrusted { .. }));
}

#[test]
fn kimi_disable_journals_removed_outcome() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join(".kimi-code");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("mcp.json"),
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}}}",
    )?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());
    let apply = kimi_code::disable(&host, 450)?;
    assert_eq!(apply.outcome, Outcome::Removed);
    assert_eq!(last_journal_outcome(&state_root)?, "removed");
    Ok(())
}

#[test]
fn gemini_disable_journals_removed_outcome() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    std::fs::write(
        home.join(".gemini/settings.json"),
        "{\"mcpServers\":{\"safari-mcp\":{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}}}",
    )?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());
    let apply = gemini::disable(&host, 451)?;
    assert_eq!(apply.outcome, Outcome::Removed);
    assert_eq!(last_journal_outcome(&state_root)?, "removed");
    Ok(())
}

#[test]
fn codex_disable_journals_removed_outcome() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(
        home.join(".codex/config.toml"),
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\n",
    )?;
    let state_root = state_root_for(temp.path());
    let host = host_in(&home, &state_root, &[("PATH", "")], empty_runner());
    let apply = codex::disable(&host, 452)?;
    assert_eq!(apply.outcome, Outcome::Removed);
    assert_eq!(last_journal_outcome(&state_root)?, "removed");
    Ok(())
}

#[test]
fn codex_soft_off_resolution_reports_enabled_false() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(
        home.join(".codex/config.toml"),
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\nenabled = false\n",
    )?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let resolution = codex::resolve(&host)?;
    assert_eq!(resolution.ownership, Ownership::Equivalent);
    assert!(!resolution.enabled);
    Ok(())
}

#[test]
fn gemini_parser_accepts_utf16_surrogate_pair() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    std::fs::write(
        &settings,
        r#"{"mcpServers":{"sibling":{"command":"\uD83D\uDE00"}}}"#,
    )?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let apply = gemini::enable(&host, 320)?;
    assert_eq!(apply.outcome, Outcome::Written);
    let text = std::fs::read_to_string(&settings)?;
    assert!(text.contains(r"\uD83D\uDE00"));
    assert_eq!(gemini::resolve(&host)?.ownership, Ownership::Equivalent);
    Ok(())
}

#[test]
fn gemini_parser_rejects_unpaired_and_invalid_surrogates() -> Result<(), Box<dyn std::error::Error>>
{
    let low = gemini_unparsable_case(r#"{"a":"\uDC00"}"#)?;
    let invalid_low = gemini_unparsable_case(r#"{"a":"\uD83D\u0041"}"#)?;
    let high = gemini_unparsable_case(r#"{"a":"\uD83D"}"#)?;
    assert!(matches!(low, AdapterError::Unparsable { .. }));
    assert!(matches!(invalid_low, AdapterError::Unparsable { .. }));
    assert!(matches!(high, AdapterError::Unparsable { .. }));
    Ok(())
}

fn deeply_nested_settings(depth: usize) -> String {
    let mut text = String::from("{\"a\":");
    for _ in 0..depth {
        text.push('[');
    }
    text.push('0');
    for _ in 0..depth {
        text.push(']');
    }
    text.push('}');
    text
}

#[test]
fn gemini_refuses_deeply_nested_settings() -> Result<(), Box<dyn std::error::Error>> {
    let content = deeply_nested_settings(100);
    let error = gemini_unparsable_case(&content)?;
    assert!(matches!(error, AdapterError::Unparsable { .. }));
    Ok(())
}

#[test]
fn gemini_refuses_oversized_settings() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(home.join(".gemini"))?;
    let settings = home.join(".gemini/settings.json");
    let oversized = vec![b' '; 1024 * 1024 + 1];
    std::fs::write(&settings, &oversized)?;
    let host = host_in(
        &home,
        &state_root_for(temp.path()),
        &[("PATH", "")],
        empty_runner(),
    );
    let result = gemini::enable(&host, 321);
    assert!(matches!(result, Err(AdapterError::Unparsable { .. })));
    assert_eq!(std::fs::read(&settings)?, oversized);
    Ok(())
}

#[test]
fn agent_host_with_lookup_uses_injected_state_root() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = temp.path().join("InjectedAntonCU");
    std::fs::create_dir_all(&home)?;
    let root_string = state_root.display().to_string();
    let host = AgentHost::with_lookup(&home, |key| {
        (key == cu_core::paths::DATA_DIR_ENV).then(|| root_string.clone())
    });
    assert_eq!(host.state_root(), state_root);
    assert_eq!(host.env_value("PATH"), None);
    assert_eq!(host.uid(), real_uid());
    Ok(())
}
