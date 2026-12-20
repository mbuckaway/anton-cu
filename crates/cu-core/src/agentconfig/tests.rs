// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the platform-independent agent configuration contract.

use std::io;
use std::path::PathBuf;

use serde_json::json;

use super::{
    AdapterError, AdapterKind, AgentDetection, AgentHostPath, AgentId, Conflict, DetectionReport,
    Journal, JournalEntry, Outcome, Ownership, classify_entry, decode_journal, encode_journal,
    matches_safari_entry, safari_args, safari_conflict, sha256_hex,
};

#[test]
fn test_agentconfig_agent_id_round_trips_every_variant() {
    for agent in AgentId::ALL {
        assert_eq!(AgentId::parse(agent.as_str()), Some(agent));
    }
    assert_eq!(AgentId::parse("unknown"), None);
    assert_eq!(AgentId::parse("Claude Code"), None);
}

#[test]
fn test_agentconfig_agent_id_names_and_adapters() {
    assert_eq!(AgentId::ClaudeCode.as_str(), "claude_code");
    assert_eq!(AgentId::Codex.as_str(), "codex");
    assert_eq!(AgentId::Gemini.as_str(), "gemini");
    assert_eq!(AgentId::KimiCode.as_str(), "kimi_code");
    assert_eq!(AgentId::ClaudeCode.display_name(), "Claude Code");
    assert_eq!(AgentId::Codex.display_name(), "Codex");
    assert_eq!(AgentId::Gemini.display_name(), "Gemini");
    assert_eq!(AgentId::KimiCode.display_name(), "Kimi Code");
    assert_eq!(AgentId::ClaudeCode.to_string(), "Claude Code");
    assert_eq!(AgentId::ClaudeCode.adapter(), AdapterKind::ClaudeCli);
    assert_eq!(AgentId::Codex.adapter(), AdapterKind::CodexToml);
    assert_eq!(AgentId::Gemini.adapter(), AdapterKind::GeminiJsonc);
    assert_eq!(AgentId::KimiCode.adapter(), AdapterKind::KimiJson);
    assert_eq!(AdapterKind::ClaudeCli.as_str(), "claude_cli");
    assert_eq!(AdapterKind::CodexToml.as_str(), "codex_toml");
    assert_eq!(AdapterKind::GeminiJsonc.as_str(), "gemini_jsonc");
    assert_eq!(AdapterKind::KimiJson.as_str(), "kimi_json");
}

#[test]
fn test_agentconfig_ownership_and_outcome_names() {
    assert_eq!(Ownership::Absent.as_str(), "absent");
    assert_eq!(Ownership::Equivalent.as_str(), "equivalent");
    assert_eq!(Ownership::Conflict.as_str(), "conflict");
    assert_eq!(Outcome::Written.as_str(), "written");
    assert_eq!(Outcome::AlreadyEquivalent.as_str(), "already_equivalent");
    assert_eq!(Outcome::Removed.as_str(), "removed");
    assert_eq!(Outcome::SkippedAbsent.as_str(), "skipped_absent");
    assert_eq!(Outcome::Conflict.as_str(), "conflict");
    assert_eq!(Outcome::Denied.as_str(), "denied");
    assert_eq!(Outcome::Refused.as_str(), "refused");
    assert_eq!(Outcome::RolledBack.as_str(), "rolled_back");
}

#[test]
fn test_agentconfig_classify_entry_matches_absent_equivalent_conflict() {
    let expected = safari_args();
    assert!(matches_safari_entry("/usr/bin/safaridriver", &expected));
    assert!(!matches_safari_entry("/usr/bin/other", &expected));
    assert!(!matches_safari_entry("/usr/bin/safaridriver", &[]));
    assert_eq!(
        classify_entry(false, "anything", &expected),
        Ownership::Absent
    );
    assert_eq!(
        classify_entry(true, "/usr/bin/safaridriver", &expected),
        Ownership::Equivalent
    );
    assert_eq!(
        classify_entry(true, "/usr/bin/other", &expected),
        Ownership::Conflict
    );
    assert_eq!(
        classify_entry(true, "/usr/bin/safaridriver", &["--other".to_owned()]),
        Ownership::Conflict
    );
}

#[test]
fn test_agentconfig_safari_conflict_contains_existing_and_expected_diff() {
    let conflict = safari_conflict(AgentId::Codex, "/usr/bin/other", &["--other".to_owned()]);
    assert_eq!(conflict.agent, AgentId::Codex);
    assert!(conflict.diff.contains("- command = \"/usr/bin/other\""));
    assert!(conflict.diff.contains("- args = [\"--other\"]"));
    assert!(
        conflict
            .diff
            .contains("+ command = \"/usr/bin/safaridriver\"")
    );
    assert!(conflict.diff.contains("+ args = [\"--mcp\"]"));
    assert_eq!(conflict.to_string(), conflict.diff);
}

#[test]
fn test_agentconfig_conflict_new_and_equality() {
    let conflict = Conflict::new(AgentId::Gemini, "diff".to_owned());
    assert_eq!(
        conflict,
        Conflict {
            agent: AgentId::Gemini,
            diff: "diff".to_owned()
        }
    );
}

#[test]
fn test_agentconfig_adapter_error_display_covers_every_variant() {
    assert_eq!(
        AdapterError::MissingCli.to_string(),
        "the agent CLI is not on PATH"
    );
    assert_eq!(
        AdapterError::Untrusted {
            reason: "symlink".to_owned()
        }
        .to_string(),
        "the config folder is untrusted: symlink"
    );
    assert_eq!(
        AdapterError::Unparsable {
            reason: "bom".to_owned()
        }
        .to_string(),
        "the config file is unparsable: bom"
    );
    let conflict = AdapterError::Conflict(Conflict::new(AgentId::Codex, "d".to_owned()));
    assert_eq!(conflict.to_string(), "safari-mcp conflict: d");
    assert_eq!(
        AdapterError::Io(io::ErrorKind::PermissionDenied).to_string(),
        "a config file operation failed: PermissionDenied"
    );
    assert_eq!(
        AdapterError::Refused {
            reason: "missing".to_owned()
        }
        .to_string(),
        "the operation was refused: missing"
    );
    let _: &dyn std::error::Error = &conflict;
}

#[test]
fn test_agentconfig_journal_entry_and_report_accessors() {
    let entry = JournalEntry::new(
        AgentId::ClaudeCode,
        "user",
        "/tmp/.claude",
        "abc",
        Outcome::Written,
        7,
    );
    assert_eq!(entry.agent, "claude_code");
    assert_eq!(entry.scope, "user");
    assert_eq!(entry.path, "/tmp/.claude");
    assert_eq!(entry.written_hash, "abc");
    assert_eq!(entry.outcome, "written");
    assert_eq!(entry.timestamp, 7);
    assert_eq!(entry.recovery, None);
    let denied = entry.clone().with_recovery("webdriver_plist_denied");
    assert_eq!(denied.recovery.as_deref(), Some("webdriver_plist_denied"));

    let report = DetectionReport::default();
    assert!(report.is_empty());
    assert_eq!(report.get(AgentId::Codex), None);
    let detection = AgentDetection {
        agent: AgentId::Codex,
        host_path: PathBuf::from("/tmp/.codex/config.toml"),
        adapter: AdapterKind::CodexToml,
        ownership: Ownership::Absent,
        owned: false,
        enabled: false,
        diff: None,
        copy_only: false,
        error: None,
    };
    let report = DetectionReport {
        agents: vec![detection.clone()],
    };
    assert!(!report.is_empty());
    assert_eq!(report.get(AgentId::Codex), Some(&detection));
}

#[test]
fn test_agentconfig_journal_round_trips_and_defaults() {
    let mut journal = Journal::default();
    assert_eq!(journal.schema, 1);
    let id = journal.push(JournalEntry::new(
        AgentId::Gemini,
        "user",
        "/tmp/settings.json",
        "hash",
        Outcome::Written,
        11,
    ));
    assert_eq!(id, "agent-setup-1");
    let second = journal.push(JournalEntry::new(
        AgentId::KimiCode,
        "user",
        "/tmp/mcp.json",
        "hash2",
        Outcome::Removed,
        12,
    ));
    assert_eq!(second, "agent-setup-2");

    let bytes = encode_journal(&journal).expect("encode");
    let decoded = decode_journal(&bytes).expect("decode");
    assert_eq!(decoded, journal);

    let minimal: Journal = serde_json::from_value(json!({"entries": []})).expect("minimal");
    assert_eq!(minimal.schema, 1);
    assert!(minimal.entries.is_empty());
    let from_empty = decode_journal(b"{}").expect("defaults");
    assert_eq!(from_empty, Journal::default());
}

#[test]
fn test_agentconfig_journal_decode_rejects_malformed_bytes() {
    assert!(decode_journal(b"not json").is_err());
    assert!(decode_journal(b"{\"entries\": 7}").is_err());
}

#[test]
fn test_agentconfig_sha256_hex_matches_the_known_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn test_agentconfig_host_path_helpers() {
    let path = AgentHostPath::new(AgentId::KimiCode, PathBuf::from("/tmp/mcp.json"));
    assert_eq!(path.agent, AgentId::KimiCode);
    assert_eq!(path.path, PathBuf::from("/tmp/mcp.json"));
}
