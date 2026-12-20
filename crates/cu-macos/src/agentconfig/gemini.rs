// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Gemini adapter over `~/.gemini/settings.json`.
//!
//! The file is JSONC. A small hand-written parser records the byte spans of
//! `mcpServers` and its `safari-mcp` member, then the edit is spliced into the
//! original text so comments and unrelated keys survive byte-for-byte. The
//! emitted entry carries `command` and `args` only, never `type`.

use std::path::PathBuf;

use cu_core::agentconfig::{
    AdapterError, AgentId, ApplyResult, Conflict, Outcome, Ownership, classify_entry,
    safari_conflict,
};

use super::detect::{self, AgentHost, Resolution, check_trusted_dir, check_trusted_file};
use super::journal;

/// Return the Gemini host detection.
#[must_use]
pub fn detect_agent(host: &AgentHost) -> Option<PathBuf> {
    detect::detect_gemini(host)
}

const ENTRY_JSON: &str = "{\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}";
const NEW_DOCUMENT: &str = "{\n  \"mcpServers\": {\n    \"safari-mcp\": {\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}\n  }\n}\n";
const NEW_SERVERS_JSON: &str =
    "{\n    \"safari-mcp\": {\"command\":\"/usr/bin/safaridriver\",\"args\":[\"--mcp\"]}\n  }";

/// The maximum accepted `settings.json` size.
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;

/// The maximum accepted JSONC nesting depth.
const MAX_DEPTH: usize = 64;

#[derive(Debug)]
struct Member {
    key: String,
    value: Node,
    start: usize,
    end: usize,
    comma: Option<usize>,
}

#[derive(Debug)]
struct Node {
    end: usize,
    kind: Kind,
}

#[derive(Debug)]
enum Kind {
    Object(Vec<Member>),
    Array(Vec<Node>),
    String(String),
    Scalar,
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_trivia(&mut self) -> Result<(), String> {
        loop {
            while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
                self.pos += 1;
            }
            if self
                .bytes
                .get(self.pos..)
                .is_some_and(|rest| rest.starts_with(b"//"))
            {
                while self.peek().is_some_and(|byte| byte != b'\n') {
                    self.pos += 1;
                }
                continue;
            }
            if self
                .bytes
                .get(self.pos..)
                .is_some_and(|rest| rest.starts_with(b"/*"))
            {
                let Some(offset) = self
                    .bytes
                    .get(self.pos + 2..)
                    .and_then(|rest| rest.windows(2).position(|window| window == b"*/"))
                else {
                    return Err("unterminated block comment".to_owned());
                };
                self.pos += 2 + offset + 2;
                continue;
            }
            return Ok(());
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("expected a string".to_owned());
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| "unterminated string".to_owned())?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_owned())?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.parse_unicode_escape()?),
                        _ => return Err("invalid escape".to_owned()),
                    }
                }
                0x00..=0x1f => return Err("control character in string".to_owned()),
                _ => {
                    let ch = self
                        .text
                        .get(self.pos..)
                        .and_then(|rest| rest.chars().next())
                        .ok_or_else(|| "invalid string".to_owned())?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .text
            .get(self.pos..self.pos.saturating_add(4))
            .ok_or_else(|| "short unicode escape".to_owned())?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("invalid unicode escape".to_owned());
        }
        let code =
            u32::from_str_radix(digits, 16).map_err(|_| "invalid unicode escape".to_owned())?;
        self.pos += 4;
        Ok(code)
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let first = self.parse_hex4()?;
        if (0xD800..=0xDBFF).contains(&first) {
            let has_pair = self
                .text
                .get(self.pos..)
                .is_some_and(|rest| rest.starts_with("\\u"));
            if !has_pair {
                return Err("unpaired high surrogate".to_owned());
            }
            self.pos += 2;
            let second = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err("invalid low surrogate".to_owned());
            }
            let code = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
            return char::from_u32(code).ok_or_else(|| "invalid unicode scalar".to_owned());
        }
        if (0xDC00..=0xDFFF).contains(&first) {
            return Err("unpaired low surrogate".to_owned());
        }
        char::from_u32(first).ok_or_else(|| "invalid unicode scalar".to_owned())
    }

    fn parse_number(&mut self) -> Result<(), String> {
        let start = self.pos;
        while self.peek().is_some_and(|byte| {
            byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E')
        }) {
            self.pos += 1;
        }
        let slice = self
            .text
            .get(start..self.pos)
            .ok_or_else(|| "invalid number".to_owned())?;
        if slice.parse::<f64>().is_err() {
            return Err("invalid number".to_owned());
        }
        Ok(())
    }

    fn expect_literal(&mut self, literal: &str) -> Result<(), String> {
        if self
            .text
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(literal))
        {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(format!("expected {literal}"))
        }
    }

    fn parse_value(&mut self) -> Result<Node, String> {
        if self.depth >= MAX_DEPTH {
            return Err("nesting too deep".to_owned());
        }
        self.depth += 1;
        let result = self.parse_value_inner();
        self.depth -= 1;
        result
    }

    fn parse_value_inner(&mut self) -> Result<Node, String> {
        self.skip_trivia()?;
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => {
                let text = self.parse_string()?;
                Ok(Node {
                    end: self.pos,
                    kind: Kind::String(text),
                })
            }
            Some(b't') => self.parse_scalar("true"),
            Some(b'f') => self.parse_scalar("false"),
            Some(b'n') => self.parse_scalar("null"),
            Some(b'-') | Some(b'0'..=b'9') => {
                self.parse_number()?;
                Ok(Node {
                    end: self.pos,
                    kind: Kind::Scalar,
                })
            }
            _ => Err("unexpected token".to_owned()),
        }
    }

    fn parse_scalar(&mut self, literal: &str) -> Result<Node, String> {
        self.expect_literal(literal)?;
        Ok(Node {
            end: self.pos,
            kind: Kind::Scalar,
        })
    }

    fn parse_object(&mut self) -> Result<Node, String> {
        self.pos += 1;
        let mut members: Vec<Member> = Vec::new();
        self.skip_trivia()?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Node {
                end: self.pos,
                kind: Kind::Object(members),
            });
        }
        loop {
            self.skip_trivia()?;
            if self.peek() != Some(b'"') {
                return Err("object key must be a string".to_owned());
            }
            let member_start = self.pos;
            let key = self.parse_string()?;
            self.skip_trivia()?;
            if self.peek() != Some(b':') {
                return Err("expected ':' after object key".to_owned());
            }
            self.pos += 1;
            let value = self.parse_value()?;
            let mut member = Member {
                key,
                start: member_start,
                end: value.end,
                value,
                comma: None,
            };
            self.skip_trivia()?;
            match self.peek() {
                Some(b',') => {
                    member.comma = Some(self.pos);
                    self.pos += 1;
                    members.push(member);
                    self.skip_trivia()?;
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        break;
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    members.push(member);
                    break;
                }
                _ => return Err("expected ',' or '}'".to_owned()),
            }
        }
        Ok(Node {
            end: self.pos,
            kind: Kind::Object(members),
        })
    }

    fn parse_array(&mut self) -> Result<Node, String> {
        self.pos += 1;
        let mut items: Vec<Node> = Vec::new();
        self.skip_trivia()?;
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Node {
                end: self.pos,
                kind: Kind::Array(items),
            });
        }
        loop {
            self.skip_trivia()?;
            items.push(self.parse_value()?);
            self.skip_trivia()?;
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_trivia()?;
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        break;
                    }
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("expected ',' or ']'".to_owned()),
            }
        }
        Ok(Node {
            end: self.pos,
            kind: Kind::Array(items),
        })
    }
}

fn parse_jsonc(text: &str) -> Result<Node, String> {
    let mut parser = Parser::new(text);
    parser.skip_trivia()?;
    let root = parser.parse_value()?;
    parser.skip_trivia()?;
    if parser.pos != text.len() {
        return Err("trailing characters".to_owned());
    }
    Ok(root)
}

fn find_member<'a>(members: &'a [Member], key: &str) -> Option<(usize, &'a Member)> {
    members
        .iter()
        .enumerate()
        .find(|(_, member)| member.key == key)
}

fn node_string(node: &Node) -> Option<&str> {
    match &node.kind {
        Kind::String(text) => Some(text),
        _ => None,
    }
}

fn node_args(node: &Node) -> Option<Vec<String>> {
    let Kind::Array(items) = &node.kind else {
        return None;
    };
    Some(
        items
            .iter()
            .filter_map(node_string)
            .map(str::to_owned)
            .collect(),
    )
}

enum Existing<'a> {
    AbsentTop {
        members: &'a [Member],
    },
    AbsentEntry {
        object: &'a Node,
        members: &'a [Member],
    },
    Present {
        command: String,
        args: Vec<String>,
        members: &'a [Member],
        index: usize,
    },
}

fn existing_entry<'a>(root: &'a Node) -> Result<Existing<'a>, AdapterError> {
    let Kind::Object(top) = &root.kind else {
        return Err(AdapterError::Unparsable {
            reason: "the settings root is not an object".to_owned(),
        });
    };
    let Some((_, servers)) = find_member(top, "mcpServers") else {
        return Ok(Existing::AbsentTop { members: top });
    };
    let Kind::Object(servers_members) = &servers.value.kind else {
        return Err(AdapterError::Unparsable {
            reason: "mcpServers is not an object".to_owned(),
        });
    };
    let Some((index, entry)) = find_member(servers_members, "safari-mcp") else {
        return Ok(Existing::AbsentEntry {
            object: &servers.value,
            members: servers_members,
        });
    };
    let Kind::Object(entry_members) = &entry.value.kind else {
        return Ok(Existing::Present {
            command: "<not an object>".to_owned(),
            args: Vec::new(),
            members: servers_members,
            index,
        });
    };
    let command = find_member(entry_members, "command")
        .and_then(|(_, member)| node_string(&member.value))
        .unwrap_or_default()
        .to_owned();
    let args = find_member(entry_members, "args")
        .and_then(|(_, member)| node_args(&member.value))
        .unwrap_or_default();
    Ok(Existing::Present {
        command,
        args,
        members: servers_members,
        index,
    })
}

fn parse_error(error: String) -> AdapterError {
    AdapterError::Unparsable { reason: error }
}

struct Loaded {
    text: String,
    root: Node,
}

fn load(host: &AgentHost) -> Result<Option<Loaded>, AdapterError> {
    check_trusted_dir(&host.gemini_dir(), host.uid())?;
    let path = host.gemini_settings();
    check_trusted_file(&path, host.uid())?;
    match std::fs::metadata(&path) {
        Ok(meta) if meta.len() > MAX_SETTINGS_BYTES => {
            return Err(parse_error(
                "the settings file exceeds the 1 MiB cap".to_owned(),
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AdapterError::Io(error.kind())),
    }
    let bytes = std::fs::read(&path).map_err(|error| AdapterError::Io(error.kind()))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| parse_error("the settings are not valid UTF-8".to_owned()))?;
    let root = parse_jsonc(&text).map_err(parse_error)?;
    Ok(Some(Loaded { text, root }))
}

fn insert_into_object(
    text: &str,
    object: &Node,
    members: &[Member],
    key: &str,
    value_json: &str,
) -> String {
    let close = object.end.saturating_sub(1);
    let has_members = !members.is_empty();
    let trailing_comma = members.last().is_some_and(|member| member.comma.is_some());
    let prefix = if has_members && !trailing_comma {
        ","
    } else {
        ""
    };
    let insertion = format!("{prefix}\n  \"{key}\": {value_json}\n");
    let before = text.get(..close).unwrap_or_default();
    let after = text.get(close..).unwrap_or_default();
    format!("{before}{insertion}{after}")
}

fn remove_member_text(text: &str, members: &[Member], index: usize) -> String {
    let Some(member) = members.get(index) else {
        return text.to_owned();
    };
    let (start, end) = match member.comma {
        Some(comma) => (member.start, comma + 1),
        None => match members
            .get(index.wrapping_sub(1))
            .filter(|_| index > 0)
            .and_then(|previous| previous.comma)
        {
            Some(previous_comma) => (previous_comma, member.end),
            None => (member.start, member.end),
        },
    };
    let before = text.get(..start).unwrap_or_default();
    let after = text.get(end..).unwrap_or_default();
    format!("{before}{after}")
}

fn conflict_for(command: &str, args: &[String]) -> Conflict {
    safari_conflict(AgentId::Gemini, command, args)
}

/// Resolve the existing Gemini entry.
///
/// # Errors
///
/// Return a trust, parse or I/O refusal.
pub fn resolve(host: &AgentHost) -> Result<Resolution, AdapterError> {
    let path = host.gemini_settings();
    let Some(loaded) = load(host)? else {
        return Ok(Resolution::new(Ownership::Absent, None, path));
    };
    match existing_entry(&loaded.root)? {
        Existing::AbsentTop { .. } | Existing::AbsentEntry { .. } => {
            Ok(Resolution::new(Ownership::Absent, None, path))
        }
        Existing::Present { command, args, .. } => {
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

/// Enable the entry or leave an equivalent entry in place.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn enable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let path = host.gemini_settings();
    let Some(loaded) = load(host)? else {
        let id = journal::commit_write(
            AgentId::Gemini,
            &path,
            NEW_DOCUMENT.as_bytes(),
            host.state_root(),
            timestamp,
            Outcome::Written,
        )?;
        return Ok(ApplyResult {
            agent: AgentId::Gemini,
            path,
            outcome: Outcome::Written,
            journal_id: Some(id),
        });
    };
    let new_text = match existing_entry(&loaded.root)? {
        Existing::AbsentTop { members } => insert_into_object(
            &loaded.text,
            &loaded.root,
            members,
            "mcpServers",
            NEW_SERVERS_JSON,
        ),
        Existing::AbsentEntry { object, members } => {
            insert_into_object(&loaded.text, object, members, "safari-mcp", ENTRY_JSON)
        }
        Existing::Present { command, args, .. } => {
            let ownership = classify_entry(true, &command, &args);
            if ownership == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::Gemini, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            let id = journal::record_entry(
                host.state_root(),
                AgentId::Gemini,
                &path,
                Outcome::AlreadyEquivalent,
                "",
                timestamp,
            )?;
            return Ok(ApplyResult {
                agent: AgentId::Gemini,
                path,
                outcome: Outcome::AlreadyEquivalent,
                journal_id: Some(id),
            });
        }
    };
    let id = journal::commit_write(
        AgentId::Gemini,
        &path,
        new_text.as_bytes(),
        host.state_root(),
        timestamp,
        Outcome::Written,
    )?;
    Ok(ApplyResult {
        agent: AgentId::Gemini,
        path,
        outcome: Outcome::Written,
        journal_id: Some(id),
    })
}

/// Remove the entry only when it still matches what Anton-CU wrote.
///
/// # Errors
///
/// Return a trust, parse, conflict or I/O refusal.
pub fn disable(host: &AgentHost, timestamp: u64) -> Result<ApplyResult, AdapterError> {
    let path = host.gemini_settings();
    let Some(loaded) = load(host)? else {
        let id = journal::record_entry(
            host.state_root(),
            AgentId::Gemini,
            &path,
            Outcome::SkippedAbsent,
            "",
            timestamp,
        )?;
        return Ok(ApplyResult {
            agent: AgentId::Gemini,
            path,
            outcome: Outcome::SkippedAbsent,
            journal_id: Some(id),
        });
    };
    match existing_entry(&loaded.root)? {
        Existing::AbsentTop { .. } | Existing::AbsentEntry { .. } => {
            let id = journal::record_entry(
                host.state_root(),
                AgentId::Gemini,
                &path,
                Outcome::SkippedAbsent,
                "",
                timestamp,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Gemini,
                path,
                outcome: Outcome::SkippedAbsent,
                journal_id: Some(id),
            })
        }
        Existing::Present {
            command,
            args,
            members,
            index,
        } => {
            let ownership = classify_entry(true, &command, &args);
            if ownership == Ownership::Conflict {
                let conflict = conflict_for(&command, &args);
                journal::record_conflict(host.state_root(), AgentId::Gemini, &path, timestamp)?;
                return Err(AdapterError::Conflict(conflict));
            }
            let new_text = remove_member_text(&loaded.text, members, index);
            let id = journal::commit_write(
                AgentId::Gemini,
                &path,
                new_text.as_bytes(),
                host.state_root(),
                timestamp,
                Outcome::Removed,
            )?;
            Ok(ApplyResult {
                agent: AgentId::Gemini,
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
