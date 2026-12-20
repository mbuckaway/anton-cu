// SPDX-License-Identifier: LicenseRef-Proprietary

//! Host detection and the shared `AgentHost` value for the four adapters.
//!
//! Detection reads only the documented file and CLI signals. It never
//! prompts, never writes, and skips an absent host without creating a file.

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use cu_core::agentconfig::{
    AdapterError, AgentDetection, AgentId, ApplyResult, DetectionReport, Ownership,
};

use super::{claude_code, codex, gemini, kimi_code};

/// One command invocation with a program path and explicit arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// The program path.
    pub program: PathBuf,
    /// The argument list.
    pub args: Vec<String>,
}

/// The captured result of one command invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Whether the process exited with status zero.
    pub success: bool,
    /// The captured standard output.
    pub stdout: String,
    /// The captured standard error.
    pub stderr: String,
}

/// The CLI command boundary shared by the adapters.
#[cfg_attr(test, mockall::automock)]
pub trait CommandRunner: Send + Sync {
    /// Run one command and return its captured output.
    ///
    /// # Errors
    ///
    /// Return [`AdapterError::MissingCli`] when the program cannot be spawned
    /// and [`AdapterError::Io`] for another spawn failure.
    fn run(&self, spec: CommandSpec) -> Result<CommandOutput, AdapterError>;
}

/// The default wall-clock bound for one CLI invocation.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

/// The default maximum captured bytes per output stream.
pub const OUTPUT_CAP: usize = 64 * 1024;

/// The real command runner over `std::process::Command`.
#[derive(Debug, Clone, Copy)]
pub struct SystemRunner {
    timeout: Duration,
    output_cap: usize,
}

impl Default for SystemRunner {
    fn default() -> Self {
        Self {
            timeout: COMMAND_TIMEOUT,
            output_cap: OUTPUT_CAP,
        }
    }
}

impl SystemRunner {
    /// Build a runner with explicit timeout and per-stream output cap.
    #[must_use]
    pub fn with_limits(timeout: Duration, output_cap: usize) -> Self {
        Self {
            timeout,
            output_cap,
        }
    }
}

impl CommandRunner for SystemRunner {
    fn run(&self, spec: CommandSpec) -> Result<CommandOutput, AdapterError> {
        let mut child = Command::new(&spec.program)
            .args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| spawn_error(&error))?;
        let stdout = child
            .stdout
            .take()
            .ok_or(AdapterError::Io(io::ErrorKind::Other))?;
        let stderr = child
            .stderr
            .take()
            .ok_or(AdapterError::Io(io::ErrorKind::Other))?;
        let cap = self.output_cap;
        let stdout_handle = thread::spawn(move || read_capped(stdout, cap));
        let stderr_handle = thread::spawn(move || read_capped(stderr, cap));
        let status_result = wait_with_timeout(&mut child, self.timeout);
        let stdout_bytes = stdout_handle.join().unwrap_or_default();
        let stderr_bytes = stderr_handle.join().unwrap_or_default();
        let status = status_result?;
        Ok(CommandOutput {
            success: status.success(),
            stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
            stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
        })
    }
}

fn spawn_error(error: &io::Error) -> AdapterError {
    if error.kind() == io::ErrorKind::NotFound {
        AdapterError::MissingCli
    } else {
        AdapterError::Io(error.kind())
    }
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Result<ExitStatus, AdapterError> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(AdapterError::Io(io::ErrorKind::TimedOut));
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(AdapterError::Io(error.kind())),
        }
    }
}

fn read_capped(mut reader: impl Read, cap: usize) -> Vec<u8> {
    let mut captured = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                let remaining = cap.saturating_sub(captured.len());
                if remaining > 0 {
                    let take = remaining.min(count);
                    if let Some(part) = chunk.get(..take) {
                        captured.extend_from_slice(part);
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    captured
}

/// The shared host value the four adapters read.
#[derive(Clone)]
pub struct AgentHost {
    home: PathBuf,
    state_root: PathBuf,
    env: BTreeMap<String, String>,
    uid: u32,
    runner: Arc<dyn CommandRunner + Send + Sync>,
}

impl AgentHost {
    /// Build the host from the process environment and `home`.
    #[must_use]
    pub fn system(home: impl Into<PathBuf>) -> Self {
        Self::with_lookup(home, cu_core::config::env_value)
    }

    /// Build the host from an injected environment lookup and `home`.
    #[must_use]
    pub fn with_lookup(home: impl Into<PathBuf>, lookup: impl Fn(&str) -> Option<String>) -> Self {
        let home = home.into();
        let mut env = BTreeMap::new();
        for key in ["PATH", "KIMI_CODE_HOME", "HOME"] {
            if let Some(value) = lookup(key) {
                env.insert(key.to_owned(), value);
            }
        }
        let state_root = cu_core::paths::InstallPaths::resolve(|key| lookup(key), &home)
            .state_root()
            .to_path_buf();
        Self {
            home,
            state_root,
            env,
            uid: crate::ffi::current_uid(),
            runner: Arc::new(SystemRunner::default()),
        }
    }

    /// Build a host from explicit values for tests and callers.
    #[must_use]
    pub fn synthetic(
        home: impl Into<PathBuf>,
        state_root: impl Into<PathBuf>,
        env: BTreeMap<String, String>,
        uid: u32,
        runner: Arc<dyn CommandRunner + Send + Sync>,
    ) -> Self {
        Self {
            home: home.into(),
            state_root: state_root.into(),
            env,
            uid,
            runner,
        }
    }

    /// Return the home directory.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Return the Anton-CU state root used for the journal and backups.
    #[must_use]
    pub fn state_root(&self) -> &Path {
        &self.state_root
    }

    /// Return one injected environment value.
    #[must_use]
    pub fn env_value(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(String::as_str)
    }

    /// Return the expected user id for trust checks.
    #[must_use]
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// Return the CLI command runner.
    #[must_use]
    pub fn runner(&self) -> &dyn CommandRunner {
        self.runner.as_ref()
    }

    /// Return the Claude Code host directory.
    #[must_use]
    pub fn claude_dir(&self) -> PathBuf {
        self.home.join(".claude")
    }

    /// Return the Claude Code JSON file.
    #[must_use]
    pub fn claude_json(&self) -> PathBuf {
        self.home.join(".claude.json")
    }

    /// Return the Codex host directory.
    #[must_use]
    pub fn codex_dir(&self) -> PathBuf {
        self.home.join(".codex")
    }

    /// Return the Codex configuration path.
    #[must_use]
    pub fn codex_config(&self) -> PathBuf {
        self.codex_dir().join("config.toml")
    }

    /// Return the Gemini host directory.
    #[must_use]
    pub fn gemini_dir(&self) -> PathBuf {
        self.home.join(".gemini")
    }

    /// Return the Gemini settings path.
    #[must_use]
    pub fn gemini_settings(&self) -> PathBuf {
        self.gemini_dir().join("settings.json")
    }

    /// Return the Kimi Code home from `$KIMI_CODE_HOME` or `~/.kimi-code`.
    #[must_use]
    pub fn kimi_home(&self) -> PathBuf {
        self.env_value("KIMI_CODE_HOME")
            .filter(|value| !value.is_empty())
            .map_or_else(|| self.home.join(".kimi-code"), PathBuf::from)
    }

    /// Return the Kimi Code user-scope configuration path.
    #[must_use]
    pub fn kimi_config(&self) -> PathBuf {
        self.kimi_home().join("mcp.json")
    }
}

/// The resolved ownership of one agent's existing entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The ownership classification.
    pub ownership: Ownership,
    /// Whether an equivalent entry is active rather than soft-disabled.
    pub enabled: bool,
    /// The conflict diff, when the ownership is a conflict.
    pub diff: Option<String>,
    /// The path the adapter manages.
    pub path: PathBuf,
}

impl Resolution {
    /// Build a resolution; an equivalent entry is enabled by default.
    #[must_use]
    pub fn new(ownership: Ownership, diff: Option<String>, path: PathBuf) -> Self {
        Self {
            ownership,
            enabled: ownership == Ownership::Equivalent,
            diff,
            path,
        }
    }
}

/// Report whether `path` is an executable file.
#[must_use]
pub fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Find an executable `name` in the host's `PATH`.
#[must_use]
pub fn find_on_path(host: &AgentHost, name: &str) -> Option<PathBuf> {
    let path = host.env_value("PATH")?;
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(name))
        .find(|candidate| is_executable(candidate))
}

/// Reject a directory that is a symlink, foreign-owned or group/world-writable.
///
/// # Errors
///
/// Return [`AdapterError::Untrusted`] when the directory fails a check, and
/// [`AdapterError::Io`] when its metadata cannot be read.
pub fn check_trusted_dir(path: &Path, uid: u32) -> Result<(), AdapterError> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(AdapterError::Io(error.kind())),
    };
    if meta.file_type().is_symlink() {
        return Err(untrusted(path, "is a symlink"));
    }
    if !meta.is_dir() {
        return Err(untrusted(path, "is not a directory"));
    }
    check_owner_and_mode(&meta, path, uid)
}

/// Reject a file that is a symlink, foreign-owned or group/world-writable.
///
/// # Errors
///
/// Return [`AdapterError::Untrusted`] when the file fails a check, and
/// [`AdapterError::Io`] when its metadata cannot be read.
pub fn check_trusted_file(path: &Path, uid: u32) -> Result<(), AdapterError> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(AdapterError::Io(error.kind())),
    };
    if meta.file_type().is_symlink() {
        return Err(untrusted(path, "is a symlink"));
    }
    if !meta.is_file() {
        return Err(untrusted(path, "is not a file"));
    }
    check_owner_and_mode(&meta, path, uid)
}

fn untrusted(path: &Path, detail: &str) -> AdapterError {
    AdapterError::Untrusted {
        reason: format!("{} {detail}", path.display()),
    }
}

fn check_owner_and_mode(
    meta: &std::fs::Metadata,
    path: &Path,
    uid: u32,
) -> Result<(), AdapterError> {
    if meta.uid() != uid {
        return Err(untrusted(path, "is not owned by the user"));
    }
    let mode = meta.permissions().mode() & 0o777;
    if mode & 0o022 != 0 {
        return Err(untrusted(path, "is group or world writable"));
    }
    Ok(())
}

/// Detect Claude Code from `~/.claude`, `~/.claude.json` or the CLI.
#[must_use]
pub fn detect_claude(host: &AgentHost) -> Option<PathBuf> {
    let dir = host.claude_dir();
    if dir.is_dir() {
        return Some(dir);
    }
    let json = host.claude_json();
    if json.is_file() {
        return Some(json);
    }
    find_on_path(host, "claude").map(|_| host.claude_dir())
}

/// Detect Codex from `~/.codex/config.toml`, `~/.codex` or the CLI.
#[must_use]
pub fn detect_codex(host: &AgentHost) -> Option<PathBuf> {
    let config = host.codex_config();
    if config.is_file() || host.codex_dir().is_dir() {
        return Some(config);
    }
    find_on_path(host, "codex").map(|_| config)
}

/// Detect Gemini from `~/.gemini/settings.json` or `~/.gemini`.
#[must_use]
pub fn detect_gemini(host: &AgentHost) -> Option<PathBuf> {
    let settings = host.gemini_settings();
    if settings.is_file() || host.gemini_dir().is_dir() {
        Some(settings)
    } else {
        None
    }
}

/// Resolve the per-agent host path for `agent`.
#[must_use]
pub fn agent_path(agent: AgentId, host: &AgentHost) -> PathBuf {
    match agent {
        AgentId::ClaudeCode => host.claude_dir(),
        AgentId::Codex => host.codex_config(),
        AgentId::Gemini => host.gemini_settings(),
        AgentId::KimiCode => host.kimi_config(),
    }
}

/// Detect every present agent and classify each existing entry.
#[must_use]
pub fn detect_and_resolve(host: &AgentHost) -> DetectionReport {
    let mut agents = Vec::new();
    for agent in AgentId::ALL {
        let Some(host_path) = detect_one(agent, host) else {
            continue;
        };
        if agent == AgentId::ClaudeCode && find_on_path(host, "claude").is_none() {
            agents.push(AgentDetection {
                agent,
                host_path,
                adapter: agent.adapter(),
                ownership: Ownership::Absent,
                owned: false,
                enabled: false,
                diff: None,
                copy_only: true,
                error: Some(AdapterError::MissingCli.to_string()),
            });
            continue;
        }
        agents.push(resolve_one(agent, host, host_path));
    }
    DetectionReport { agents }
}

fn detect_one(agent: AgentId, host: &AgentHost) -> Option<PathBuf> {
    match agent {
        AgentId::ClaudeCode => detect_claude(host),
        AgentId::Codex => detect_codex(host),
        AgentId::Gemini => detect_gemini(host),
        AgentId::KimiCode => kimi_code::detect(host),
    }
}

fn resolve_one(agent: AgentId, host: &AgentHost, host_path: PathBuf) -> AgentDetection {
    let resolution = match agent {
        AgentId::ClaudeCode => claude_code::resolve(host),
        AgentId::Codex => codex::resolve(host),
        AgentId::Gemini => gemini::resolve(host),
        AgentId::KimiCode => kimi_code::resolve(host),
    };
    match resolution {
        Ok(resolved) => AgentDetection {
            agent,
            host_path,
            adapter: agent.adapter(),
            ownership: resolved.ownership,
            owned: resolved.ownership == Ownership::Equivalent,
            enabled: resolved.enabled,
            diff: resolved.diff,
            copy_only: false,
            error: None,
        },
        Err(error) => AgentDetection {
            agent,
            host_path,
            adapter: agent.adapter(),
            ownership: Ownership::Absent,
            owned: false,
            enabled: false,
            diff: None,
            copy_only: matches!(error, AdapterError::MissingCli),
            error: Some(error.to_string()),
        },
    }
}

/// Apply the enable or disable operation to one detected agent.
///
/// # Errors
///
/// Return the adapter refusal for the agent.
pub fn apply_agent(
    agent: AgentId,
    host: &AgentHost,
    enabled: bool,
    timestamp: u64,
) -> Result<ApplyResult, AdapterError> {
    match agent {
        AgentId::ClaudeCode => claude_code::apply(host, enabled, timestamp),
        AgentId::Codex => codex::apply(host, enabled, timestamp),
        AgentId::Gemini => gemini::apply(host, enabled, timestamp),
        AgentId::KimiCode => kimi_code::apply(host, enabled, timestamp),
    }
}
