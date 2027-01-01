// SPDX-License-Identifier: MIT

//! CLI tool dispatch over the same UDS client paths as the MCP front-end.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use clap::Parser;
use cu_core::attachment::{Attachment, decode_base64};
use cu_service::mcp::client::{ClientError, FrameChannel, ToolCall, ToolClient, UdsClient};
use cu_service::mcp::recording;
use cu_service::mcp::result::ToolReply;
use serde_json::{Map, Value, json};

use super::RunError;
use super::command::{Cli, Command, Common};

/// The tool-call seam of the CLI; unit tests replace it with a mock.
///
/// The binary target links the library without `cfg(test)`, so this thin seam
/// over [`ToolClient`] gives the binary unit tests a `mockall` double.
#[cfg_attr(test, mockall::automock)]
pub trait CommandClient {
    /// Run one tool call.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] for a transport refusal or an unreachable service.
    fn call_tool(&mut self, call: ToolCall) -> Result<ToolReply, ClientError>;

    /// Run one admin op.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] for a transport refusal or an unreachable service.
    fn call_admin(&mut self, op: &str, args: Map<String, Value>) -> Result<ToolReply, ClientError>;
}

impl<C: FrameChannel> CommandClient for UdsClient<C> {
    fn call_tool(&mut self, call: ToolCall) -> Result<ToolReply, ClientError> {
        ToolClient::call_tool(self, call)
    }

    fn call_admin(&mut self, op: &str, args: Map<String, Value>) -> Result<ToolReply, ClientError> {
        ToolClient::call_admin(self, op, args)
    }
}

/// The CLI input and output streams for one invocation.
pub struct Io<'a> {
    /// Standard input.
    pub stdin: &'a mut dyn BufRead,
    /// Standard output.
    pub stdout: &'a mut dyn Write,
    /// Standard error.
    pub stderr: &'a mut dyn Write,
    /// Whether standard input is a terminal.
    pub is_tty: bool,
}

/// The recording state remembered across session lines.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SessionState {
    /// The session id returned by the last successful recording start.
    pub recording_session: Option<String>,
}

/// The consent prompt text prefix.
pub const CONSENT_PROMPT_PREFIX: &str = "Allow ";

/// The consent prompt text suffix.
pub const CONSENT_PROMPT_SUFFIX: &str = " to record the session? [y/N] ";

/// Ask for recording consent when the explicit flag is absent.
///
/// Return `true` only for `--consent`, an accepted interactive answer on a
/// TTY, or the exact answers `y` and `yes`. A non-TTY without `--consent`
/// returns `false` and forwards nothing.
///
/// # Errors
///
/// Return [`RunError::Output`] when the prompt cannot be written, and
/// [`RunError::Input`] when the TTY answer cannot be read.
pub fn grant_consent(
    tool: &str,
    consent_flag: bool,
    is_tty: bool,
    input: &mut dyn BufRead,
    prompt_out: &mut dyn Write,
) -> Result<bool, RunError> {
    if consent_flag {
        return Ok(true);
    }
    if !is_tty {
        return Ok(false);
    }
    write!(
        prompt_out,
        "{CONSENT_PROMPT_PREFIX}{tool}{CONSENT_PROMPT_SUFFIX}"
    )
    .and_then(|()| prompt_out.flush())
    .map_err(|error| RunError::Output(error.kind()))?;
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(0) => Ok(false),
        Ok(_) => Ok(matches!(
            line.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        )),
        Err(error) => Err(RunError::Input(error.kind())),
    }
}

/// Execute one tool or recording subcommand.
///
/// # Errors
///
/// Return the typed client, argument, consent or output failure.
pub fn execute_tool(
    command: &Command,
    common: &Common,
    client: &mut dyn CommandClient,
    state: &mut SessionState,
    io: &mut Io<'_>,
) -> Result<(), RunError> {
    if command.is_recording() {
        let tool = command
            .tool_name()
            .ok_or_else(|| RunError::SessionCommand("missing tool name".to_owned()))?;
        let reply = execute_recording(tool, command.consent_requested(), client, state, io)?;
        return write_reply(reply, common, io);
    }
    let invocation = command
        .invocation()?
        .ok_or_else(|| RunError::SessionCommand("not a tool subcommand".to_owned()))?;
    let reply = client
        .call_tool(ToolCall {
            method: invocation.method.to_owned(),
            arguments: invocation.arguments,
            deadline_ms: Some(common.deadline_ms),
        })
        .map_err(RunError::Client)?;
    write_reply(reply, common, io)
}

/// Run one recording tool through the shared recording mapping.
///
/// # Errors
///
/// Return [`RunError::ConsentDenied`] without forwarding when consent is
/// refused, and the client, mapping or output failure otherwise.
pub(super) fn execute_recording(
    tool: &str,
    consent_flag: bool,
    client: &mut dyn CommandClient,
    state: &mut SessionState,
    io: &mut Io<'_>,
) -> Result<ToolReply, RunError> {
    if recording::requires_consent(tool)
        && !grant_consent(tool, consent_flag, io.is_tty, io.stdin, io.stderr)?
    {
        return Err(RunError::ConsentDenied);
    }
    let op = recording::admin_op(tool)
        .ok_or_else(|| RunError::SessionCommand(format!("unknown recording tool: {tool}")))?;
    let args = recording::admin_arguments(tool, state.recording_session.as_deref())
        .ok_or_else(|| RunError::SessionCommand(format!("unknown recording tool: {tool}")))?;
    let reply = client.call_admin(op, args).map_err(RunError::Client)?;
    if op == recording::OP_RECORDING_START {
        remember_session(state, &reply.value);
    }
    Ok(reply)
}

/// Remember a session id from a recording start reply.
fn remember_session(state: &mut SessionState, value: &Value) {
    if let Some(session_id) = value.get("session_id").and_then(Value::as_str) {
        state.recording_session = Some(session_id.to_owned());
    }
}

/// Write one tool reply to the output stream.
///
/// # Errors
///
/// Return [`RunError::Attachment`] when an attachment cannot be written,
/// [`RunError::Output`] when the output write fails, and
/// [`RunError::ToolFailed`] after printing a tool value whose `ok` is false.
fn write_reply(reply: ToolReply, common: &Common, io: &mut Io<'_>) -> Result<(), RunError> {
    let ToolReply { value, attachments } = reply;
    let files = match &common.attachment_dir {
        Some(dir) => write_attachment_files(dir, &attachments)?,
        None => Vec::new(),
    };
    let failed = value.get("ok").and_then(Value::as_bool) == Some(false);
    if common.json {
        let output = if files.is_empty() {
            value.clone()
        } else {
            add_attachment_files(value.clone(), &files)
        };
        writeln!(io.stdout, "{output}").map_err(|error| RunError::Output(error.kind()))?;
    } else {
        for path in &files {
            writeln!(io.stdout, "{}", path.display())
                .map_err(|error| RunError::Output(error.kind()))?;
        }
        writeln!(io.stdout, "{value:#}").map_err(|error| RunError::Output(error.kind()))?;
    }
    if failed {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("tool call failed");
        return Err(RunError::ToolFailed(message.to_owned()));
    }
    Ok(())
}

/// Write each image attachment into `dir` and return the written paths.
fn write_attachment_files(
    dir: &Path,
    attachments: &[Attachment],
) -> Result<Vec<PathBuf>, RunError> {
    let mut paths = Vec::new();
    for attachment in attachments
        .iter()
        .filter(|attachment| attachment.mime_type.starts_with("image/"))
    {
        std::fs::create_dir_all(dir).map_err(|error| {
            RunError::Attachment(format!(
                "cannot create attachment directory: {:?}",
                error.kind()
            ))
        })?;
        let bytes = decode_base64(&attachment.data_base64).ok_or_else(|| {
            RunError::Attachment(format!("invalid base64 for attachment {}", attachment.id))
        })?;
        let path = dir.join(attachment_file_name(attachment));
        std::fs::write(&path, bytes).map_err(|error| {
            RunError::Attachment(format!("cannot write attachment file: {:?}", error.kind()))
        })?;
        paths.push(path);
    }
    Ok(paths)
}

/// Build a safe attachment file name from its id and media type.
fn attachment_file_name(attachment: &Attachment) -> String {
    let mut stem: String = attachment
        .id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if stem.is_empty() {
        stem = "attachment".to_owned();
    }
    format!("{stem}.{}", file_extension(&attachment.mime_type))
}

/// Map an image media type to a file extension.
fn file_extension(mime_type: &str) -> &'static str {
    match mime_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "img",
    }
}

/// Add the written attachment paths to a JSON output value.
fn add_attachment_files(value: Value, files: &[PathBuf]) -> Value {
    let paths: Vec<Value> = files
        .iter()
        .map(|path| Value::String(path.display().to_string()))
        .collect();
    match value {
        Value::Object(mut map) => {
            map.insert("attachment_files".to_owned(), Value::Array(paths));
            Value::Object(map)
        }
        other => json!({"value": other, "attachment_files": paths}),
    }
}

/// Run `anton-cu session`: read tool subcommand lines until EOF over one client.
///
/// # Errors
///
/// Return the parse, input or tool failure of the first failing line.
pub fn run_session(
    defaults: &Common,
    client: &mut dyn CommandClient,
    io: &mut Io<'_>,
) -> Result<(), RunError> {
    let mut state = SessionState::default();
    let mut line = String::new();
    loop {
        line.clear();
        match io.stdin.read_line(&mut line) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(error) => return Err(RunError::Input(error.kind())),
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cli = parse_line(trimmed)?;
        if !is_tool_command(&cli.command) {
            return Err(RunError::SessionCommand(format!(
                "subcommand is not allowed in session: {trimmed}"
            )));
        }
        let common = defaults.merged_with(&cli.common());
        execute_tool(&cli.command, &common, client, &mut state, io)?;
    }
}

/// Report whether a session line names a tool or recording subcommand.
fn is_tool_command(command: &Command) -> bool {
    !matches!(
        command,
        Command::Service | Command::Mcp | Command::Update | Command::Session
    )
}

/// Parse one session line as a CLI invocation.
///
/// # Errors
///
/// Return [`RunError::Usage`] when the line cannot be tokenized or parsed.
pub fn parse_line(line: &str) -> Result<Cli, RunError> {
    let tokens = tokenize_line(line)?;
    Cli::try_parse_from(std::iter::once("anton-cu".to_owned()).chain(tokens))
        .map_err(|error| RunError::Usage(error.to_string().trim_end().to_owned()))
}

/// Split one session line into arguments, honoring single and double quotes.
///
/// # Errors
///
/// Return [`RunError::Usage`] when a quote is not closed.
pub fn tokenize_line(line: &str) -> Result<Vec<String>, RunError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;
    for character in line.chars() {
        match quote {
            Some(marker) => {
                if character == marker {
                    quote = None;
                } else {
                    current.push(character);
                }
            }
            None => match character {
                '\'' | '"' => {
                    quote = Some(character);
                    has_token = true;
                }
                character if character.is_whitespace() => {
                    if has_token {
                        tokens.push(std::mem::take(&mut current));
                        has_token = false;
                    }
                }
                character => {
                    current.push(character);
                    has_token = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err(RunError::Usage(
            "unterminated quote in session line".to_owned(),
        ));
    }
    if has_token {
        tokens.push(current);
    }
    Ok(tokens)
}
