// SPDX-License-Identifier: LicenseRef-Proprietary

//! Platform-independent contract for the agent MCP configuration writer.
//!
//! The core crate owns the vocabulary: the four agents, ownership and outcome
//! states, conflict diffs, the journal schema and the adapter trait. The
//! macOS crate implements detection, the CLI runner and the per-agent file
//! adapters.

use std::fmt;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The server name written into every detected agent's user-scope config.
pub const SAFARI_MCP_NAME: &str = "safari-mcp";

/// The command written for the `safari-mcp` stdio entry.
pub const SAFARIDRIVER_PATH: &str = "/usr/bin/safaridriver";

/// The single argument written for the `safari-mcp` stdio entry.
pub const SAFARIDRIVER_ARG: &str = "--mcp";

/// The expected argument list for the `safari-mcp` entry.
pub const SAFARI_ENTRY_ARGS: [&str; 1] = [SAFARIDRIVER_ARG];

/// The journal schema version.
pub const JOURNAL_SCHEMA_VERSION: u32 = 1;

/// The four agents that Anton-CU detects and adapts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentId {
    /// Claude Code.
    ClaudeCode,
    /// Codex.
    Codex,
    /// Gemini.
    Gemini,
    /// Kimi Code.
    KimiCode,
}

impl AgentId {
    /// Every supported agent in stable report order.
    pub const ALL: [Self; 4] = [Self::ClaudeCode, Self::Codex, Self::Gemini, Self::KimiCode];

    /// Return the wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::KimiCode => "kimi_code",
        }
    }

    /// Return the user-facing agent name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Gemini => "Gemini",
            Self::KimiCode => "Kimi Code",
        }
    }

    /// Parse one wire name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "claude_code" => Some(Self::ClaudeCode),
            "codex" => Some(Self::Codex),
            "gemini" => Some(Self::Gemini),
            "kimi_code" => Some(Self::KimiCode),
            _ => None,
        }
    }

    /// Return the adapter kind that handles this agent.
    #[must_use]
    pub const fn adapter(self) -> AdapterKind {
        match self {
            Self::ClaudeCode => AdapterKind::ClaudeCli,
            Self::Codex => AdapterKind::CodexToml,
            Self::Gemini => AdapterKind::GeminiJsonc,
            Self::KimiCode => AdapterKind::KimiJson,
        }
    }
}

impl fmt::Display for AgentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.display_name())
    }
}

/// The adapter family that handles one agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterKind {
    /// Claude Code's own CLI.
    ClaudeCli,
    /// Codex's `config.toml` through `toml_edit`.
    CodexToml,
    /// Gemini's comment-preserving JSONC settings file.
    GeminiJsonc,
    /// Kimi Code's plain-JSON `mcp.json`.
    KimiJson,
}

impl AdapterKind {
    /// Return the wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCli => "claude_cli",
            Self::CodexToml => "codex_toml",
            Self::GeminiJsonc => "gemini_jsonc",
            Self::KimiJson => "kimi_json",
        }
    }
}

/// The ownership of an existing `safari-mcp` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ownership {
    /// No `safari-mcp` entry exists.
    Absent,
    /// The existing entry matches what Anton-CU writes.
    Equivalent,
    /// A user entry differs and is never overwritten.
    Conflict,
}

impl Ownership {
    /// Return the wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Equivalent => "equivalent",
            Self::Conflict => "conflict",
        }
    }
}

/// The per-agent result of a write or removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Anton-CU wrote the entry.
    Written,
    /// The entry already matched what Anton-CU writes.
    AlreadyEquivalent,
    /// Anton-CU removed its entry.
    Removed,
    /// The agent is not detected or has no entry.
    SkippedAbsent,
    /// A user entry differs and was refused.
    Conflict,
    /// A permission or provenance refusal stopped the operation.
    Denied,
    /// Another typed refusal stopped the operation.
    Refused,
    /// A read-back mismatch was rolled back.
    RolledBack,
}

impl Outcome {
    /// Return the wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Written => "written",
            Self::AlreadyEquivalent => "already_equivalent",
            Self::Removed => "removed",
            Self::SkippedAbsent => "skipped_absent",
            Self::Conflict => "conflict",
            Self::Denied => "denied",
            Self::Refused => "refused",
            Self::RolledBack => "rolled_back",
        }
    }
}

/// A refusal diff for a differing user entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    /// The agent whose entry differs.
    pub agent: AgentId,
    /// The user-facing diff text.
    pub diff: String,
}

impl Conflict {
    /// Build a conflict for `agent` with `diff`.
    #[must_use]
    pub fn new(agent: AgentId, diff: String) -> Self {
        Self { agent, diff }
    }
}

impl fmt::Display for Conflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.diff)
    }
}

/// A typed adapter failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// The agent CLI is not on PATH and the agent stays copy-only.
    MissingCli,
    /// The config folder or file failed the ownership or mode check.
    Untrusted {
        /// The reason the path was refused.
        reason: String,
    },
    /// The config file could not be parsed and was not reformatted.
    Unparsable {
        /// The reason parsing failed.
        reason: String,
    },
    /// A differing user entry was refused.
    Conflict(Conflict),
    /// A file operation failed.
    Io(io::ErrorKind),
    /// Another typed refusal.
    Refused {
        /// The reason the operation was refused.
        reason: String,
    },
}

impl fmt::Display for AdapterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCli => formatter.write_str("the agent CLI is not on PATH"),
            Self::Untrusted { reason } => {
                write!(formatter, "the config folder is untrusted: {reason}")
            }
            Self::Unparsable { reason } => {
                write!(formatter, "the config file is unparsable: {reason}")
            }
            Self::Conflict(conflict) => write!(formatter, "safari-mcp conflict: {conflict}"),
            Self::Io(kind) => write!(formatter, "a config file operation failed: {kind:?}"),
            Self::Refused { reason } => write!(formatter, "the operation was refused: {reason}"),
        }
    }
}

impl std::error::Error for AdapterError {}

/// One journal record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// The agent id or subsystem name.
    pub agent: String,
    /// The scope that was written, for example `user`.
    pub scope: String,
    /// The path that was written.
    pub path: String,
    /// The hex SHA-256 of the exact bytes Anton-CU wrote, or empty.
    pub written_hash: String,
    /// The outcome name.
    pub outcome: String,
    /// The Unix timestamp in seconds.
    #[serde(default)]
    pub timestamp: u64,
    /// A typed recovery code, when the outcome carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
}

impl JournalEntry {
    /// Build a journal entry.
    #[must_use]
    pub fn new(
        agent: AgentId,
        scope: &str,
        path: impl Into<String>,
        written_hash: impl Into<String>,
        outcome: Outcome,
        timestamp: u64,
    ) -> Self {
        Self {
            agent: agent.as_str().to_owned(),
            scope: scope.to_owned(),
            path: path.into(),
            written_hash: written_hash.into(),
            outcome: outcome.as_str().to_owned(),
            timestamp,
            recovery: None,
        }
    }

    /// Attach a recovery code.
    #[must_use]
    pub fn with_recovery(mut self, recovery: &str) -> Self {
        self.recovery = Some(recovery.to_owned());
        self
    }
}

/// The `agent-setup.json` journal document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// The schema version.
    #[serde(default = "default_schema")]
    pub schema: u32,
    /// The recorded entries in order.
    #[serde(default)]
    pub entries: Vec<JournalEntry>,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            schema: JOURNAL_SCHEMA_VERSION,
            entries: Vec::new(),
        }
    }
}

impl Journal {
    /// Append an entry and return its journal id.
    pub fn push(&mut self, entry: JournalEntry) -> String {
        self.entries.push(entry);
        format!("agent-setup-{}", self.entries.len())
    }
}

/// Return the default journal schema version for serde defaults.
fn default_schema() -> u32 {
    JOURNAL_SCHEMA_VERSION
}

/// Encode a journal as compact JSON bytes.
///
/// # Errors
///
/// Return the `serde_json` error when the journal cannot be encoded.
pub fn encode_journal(journal: &Journal) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(journal)
}

/// Decode journal bytes, accepting an empty object with defaults.
///
/// # Errors
///
/// Return the `serde_json` error when the bytes are not a valid journal.
pub fn decode_journal(bytes: &[u8]) -> Result<Journal, serde_json::Error> {
    serde_json::from_slice(bytes)
}

/// Return the lowercase hex SHA-256 of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = fmt::Write::write_fmt(&mut text, format_args!("{byte:02x}"));
    }
    text
}

/// Return the expected argument list for the `safari-mcp` entry.
#[must_use]
pub fn safari_args() -> Vec<String> {
    SAFARI_ENTRY_ARGS
        .iter()
        .map(|arg| (*arg).to_owned())
        .collect()
}

/// Report whether a command and argument list match Anton-CU's entry.
#[must_use]
pub fn matches_safari_entry(command: &str, args: &[String]) -> bool {
    command == SAFARIDRIVER_PATH
        && args.len() == SAFARI_ENTRY_ARGS.len()
        && args
            .iter()
            .zip(SAFARI_ENTRY_ARGS.iter())
            .all(|(actual, expected)| actual == expected)
}

/// Classify a present or absent entry.
#[must_use]
pub fn classify_entry(present: bool, command: &str, args: &[String]) -> Ownership {
    if !present {
        return Ownership::Absent;
    }
    if matches_safari_entry(command, args) {
        Ownership::Equivalent
    } else {
        Ownership::Conflict
    }
}

/// Build the conflict diff for a differing user entry.
#[must_use]
pub fn safari_conflict(agent: AgentId, command: &str, args: &[String]) -> Conflict {
    let expected = SAFARI_ENTRY_ARGS.to_vec();
    let diff = format!(
        "- command = {command:?}\n- args = {args:?}\n+ command = {SAFARIDRIVER_PATH:?}\n+ args = {expected:?}"
    );
    Conflict::new(agent, diff)
}

/// The host path and adapter that one detected agent resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentHostPath {
    /// The agent.
    pub agent: AgentId,
    /// The host path that was detected.
    pub path: PathBuf,
}

impl AgentHostPath {
    /// Build a host-path value.
    #[must_use]
    pub fn new(agent: AgentId, path: PathBuf) -> Self {
        Self { agent, path }
    }
}

/// One detected agent with its ownership classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDetection {
    /// The agent.
    pub agent: AgentId,
    /// The host path that was detected.
    pub host_path: PathBuf,
    /// The adapter kind that handles the agent.
    pub adapter: AdapterKind,
    /// The ownership of an existing `safari-mcp` entry.
    pub ownership: Ownership,
    /// Whether the entry is Anton-CU's to remove.
    pub owned: bool,
    /// Whether the existing entry is active (an equivalent soft-off entry is false).
    pub enabled: bool,
    /// The conflict diff, when the ownership is a conflict.
    pub diff: Option<String>,
    /// Whether the agent is copy-only because its CLI is missing.
    pub copy_only: bool,
    /// A typed detection error, when ownership could not be resolved.
    pub error: Option<String>,
}

/// The result of one detection pass over the four agents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetectionReport {
    /// The detected agents, in stable agent order.
    pub agents: Vec<AgentDetection>,
}

impl DetectionReport {
    /// Return the detection for `agent`, when detected.
    #[must_use]
    pub fn get(&self, agent: AgentId) -> Option<&AgentDetection> {
        self.agents.iter().find(|entry| entry.agent == agent)
    }

    /// Return whether no agent is detected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }
}

/// One applied adapter result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyResult {
    /// The agent that was applied.
    pub agent: AgentId,
    /// The host path that was touched.
    pub path: PathBuf,
    /// The outcome.
    pub outcome: Outcome,
    /// The journal id, when an entry was recorded.
    pub journal_id: Option<String>,
}

/// The contract each per-agent adapter implements.
pub trait AgentAdapter {
    /// Return the agent handled by this adapter.
    fn agent(&self) -> AgentId;

    /// Report whether the agent host is detected.
    fn detect(&self) -> bool;

    /// Classify the existing `safari-mcp` entry.
    ///
    /// # Errors
    ///
    /// Return a typed adapter error when detection or parsing fails.
    fn read_ownership(&self) -> Result<Ownership, AdapterError>;

    /// Apply the toggle state to the user-scope config.
    ///
    /// # Errors
    ///
    /// Return a typed adapter error when the write is refused.
    fn write_entry(&mut self, enabled: bool) -> Result<Outcome, AdapterError>;

    /// Remove Anton-CU's entry when it still matches what Anton-CU wrote.
    ///
    /// # Errors
    ///
    /// Return a typed adapter error when removal is refused.
    fn remove_entry(&mut self) -> Result<Outcome, AdapterError>;
}

#[cfg(test)]
mod tests;
