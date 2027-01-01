// SPDX-License-Identifier: MIT

//! Unit tests for the CLI command tree, dispatch, consent, attachments and session.

use std::io::{self, Cursor};

use clap::CommandFactory;
use clap::error::ErrorKind;
use cu_core::attachment::Attachment;
use cu_service::mcp::client::{ClientError, ToolCall};
use cu_service::mcp::recording;
use cu_service::mcp::result::ToolReply;
use mockall::predicate::eq;
use serde_json::{Map, Value, json};

use super::command::{Cli, Common, DEFAULT_DEADLINE_MS, to_arguments};
use super::dispatch::{
    CONSENT_PROMPT_PREFIX, CONSENT_PROMPT_SUFFIX, Io, MockCommandClient, SessionState,
    grant_consent, run_session, tokenize_line,
};
use super::{EXIT_USAGE, RunError, parse_cli};

fn parse_args(args: &[&str]) -> Result<Cli, clap::Error> {
    let owned: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    parse_cli(&owned)
}

fn parse_ok(args: &[&str]) -> Cli {
    parse_args(args).expect("the command line parses")
}

fn arguments(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn attachment(id: &str, mime_type: &str, data_base64: &str) -> Attachment {
    Attachment {
        id: id.to_owned(),
        screenshot_id: "shot".to_owned(),
        window_id: None,
        mime_type: mime_type.to_owned(),
        byte_length: 5,
        data_base64: data_base64.to_owned(),
        sha256: "00".repeat(32),
    }
}

fn expect_tool_once(mock: &mut MockCommandClient, call: ToolCall, reply: ToolReply) {
    mock.expect_call_tool()
        .with(eq(call))
        .times(1)
        .returning(move |_| Ok(reply.clone()));
}

fn expect_admin_once(
    mock: &mut MockCommandClient,
    op: &str,
    args: Map<String, Value>,
    reply: ToolReply,
) {
    mock.expect_call_admin()
        .with(eq(op.to_owned()), eq(args))
        .times(1)
        .returning(move |_, _| Ok(reply.clone()));
}

fn run_tool(
    args: &[&str],
    client: &mut MockCommandClient,
    is_tty: bool,
    input: &str,
) -> (Result<(), RunError>, String, String, SessionState) {
    let cli = parse_ok(args);
    let common = cli.common();
    let mut state = SessionState::default();
    let mut stdin = Cursor::new(input.as_bytes());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let result = {
        let mut io = Io {
            stdin: &mut stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
            is_tty,
        };
        super::dispatch::execute_tool(&cli.command, &common, client, &mut state, &mut io)
    };
    (
        result,
        String::from_utf8(stdout).unwrap_or_default(),
        String::from_utf8(stderr).unwrap_or_default(),
        state,
    )
}

fn run_session_lines(
    defaults: &Common,
    client: &mut MockCommandClient,
    input: &str,
    is_tty: bool,
) -> (Result<(), RunError>, String, String) {
    let mut stdin = Cursor::new(input.as_bytes());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let result = {
        let mut io = Io {
            stdin: &mut stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
            is_tty,
        };
        run_session(defaults, client, &mut io)
    };
    (
        result,
        String::from_utf8(stdout).unwrap_or_default(),
        String::from_utf8(stderr).unwrap_or_default(),
    )
}

fn subcommand_snake_names() -> Vec<String> {
    let mut names: Vec<String> = Cli::command()
        .get_subcommands()
        .map(|sub| sub.get_name().replace('-', "_"))
        .collect();
    names.sort();
    names
}

fn assert_kebab_args(command: &clap::Command) {
    for argument in command.get_arguments() {
        let id = argument.get_id().as_str();
        if id == "help" || id == "version" {
            continue;
        }
        let long = argument
            .get_long()
            .expect("every custom arg has a long flag");
        assert!(!long.contains('_'), "snake_case flag: --{long}");
        assert!(
            long.chars().all(|character| character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-'),
            "non-kebab flag: --{long}"
        );
        assert_eq!(argument.get_short(), None, "short flag on --{long}");
        assert_eq!(argument.get_all_aliases(), None, "alias on --{long}");
    }
    for subcommand in command.get_subcommands() {
        assert_kebab_args(subcommand);
    }
}

fn assert_invocation(argv: &[&str], expected_method: &str, expected: Value) {
    let cli = parse_ok(argv);
    assert_eq!(cli.command.tool_name(), Some(expected_method));
    let invocation = cli
        .command
        .invocation()
        .expect("arguments encode")
        .expect("tool invocation");
    assert_eq!(invocation.method, expected_method);
    assert_eq!(Value::Object(invocation.arguments), expected);
}

fn assert_invocation_table(cases: &[(&[&str], &str, Value)]) {
    for (argv, method, expected) in cases {
        assert_invocation(argv, method, expected.clone());
    }
}

fn assert_help_contains(help: &str, names: &[String]) {
    for name in names {
        assert!(help.contains(name), "help omits {name}");
    }
}

fn assert_debug_tap_invocation() {
    if cu_core::tools::debug_tap::available() {
        assert_invocation(
            &["debug-tap", "--pid", "42", "--seconds", "1.5"],
            "debug_tap",
            json!({"pid": 42, "seconds": 1.5}),
        );
    } else {
        assert_eq!(
            parse_args(&["debug-tap", "--pid", "42"]).map_err(|error| error.kind()),
            Err(ErrorKind::InvalidSubcommand)
        );
    }
}

#[test]
fn test_cli_subcommand_names_match_active_and_recording_tool_surface() {
    // Arrange
    let mut expected: Vec<String> = cu_core::tools::registry::active_methods()
        .iter()
        .chain(recording::recording_tool_names().iter())
        .map(|name| (*name).to_owned())
        .collect();
    expected.sort();
    let mut expected_with_verbs = expected.clone();
    expected_with_verbs.extend(
        ["service", "mcp", "update", "session"]
            .iter()
            .map(|name| (*name).to_owned()),
    );
    expected_with_verbs.sort();

    // Act
    let actual = subcommand_snake_names();

    // Assert
    assert_eq!(actual, expected_with_verbs);
    assert_eq!(
        actual.len(),
        24 + 4 + usize::from(cu_core::tools::debug_tap::available())
    );
}

#[test]
fn test_cli_debug_tap_subcommand_presence_matches_feature() {
    // Arrange
    let names = subcommand_snake_names();

    // Act
    let has_subcommand = names.contains(&"debug_tap".to_owned());
    let has_tool = cu_core::tools::registry::active_methods().contains(&"debug_tap");

    // Assert
    assert_eq!(has_subcommand, has_tool);
}

#[test]
fn test_cli_help_lists_session_and_every_tool_subcommand() {
    // Arrange
    let mut expected: Vec<String> = cu_core::tools::registry::active_methods()
        .iter()
        .chain(recording::recording_tool_names().iter())
        .map(|name| name.replace('_', "-"))
        .collect();
    expected.push("session".to_owned());
    expected.push("service".to_owned());
    expected.push("mcp".to_owned());
    expected.push("update".to_owned());

    // Act
    let help = Cli::command().render_help().to_string();

    // Assert
    assert_help_contains(&help, &expected);
}

#[test]
fn test_cli_help_uses_only_anton_names() {
    // Arrange
    let mut command = Cli::command();
    let mut help = command.render_long_help().to_string();
    command.build();
    for subcommand in command.get_subcommands_mut() {
        help.push_str(&subcommand.render_long_help().to_string());
    }
    let lower = help.to_lowercase();

    // Assert
    assert!(
        !lower.contains("kimi") && !lower.contains("moonshot"),
        "CLI help must not expose Kimi oracle names"
    );
}

#[test]
fn test_cli_custom_flags_are_single_kebab_case_long_flags() {
    // Arrange
    let command = Cli::command();

    // Act
    assert_kebab_args(&command);

    // Assert
    let root_longs: Vec<String> = command
        .get_arguments()
        .filter_map(|argument| argument.get_long().map(str::to_owned))
        .collect();
    assert!(root_longs.contains(&"deadline-ms".to_owned()));
    assert!(root_longs.contains(&"attachment-dir".to_owned()));
    assert!(root_longs.contains(&"json".to_owned()));
}

#[test]
fn test_cli_complex_argument_flags_are_present() {
    // Arrange
    let command = Cli::command();
    let get_app_state = command
        .find_subcommand("get-app-state")
        .expect("get-app-state subcommand");
    let drag_paths = command
        .find_subcommand("drag-paths")
        .expect("drag-paths subcommand");

    // Act
    let app_longs: Vec<&str> = get_app_state
        .get_arguments()
        .filter_map(|argument| argument.get_long())
        .collect();
    let drag_longs: Vec<&str> = drag_paths
        .get_arguments()
        .filter_map(|argument| argument.get_long())
        .collect();

    // Assert
    assert!(app_longs.contains(&"rect-json"));
    assert!(app_longs.contains(&"additional-window-ids"));
    assert!(drag_longs.contains(&"paths-json"));
}

#[test]
fn test_cli_rejects_snake_case_flag_alias() {
    // Arrange
    let args = ["get-app-state", "--ax_filter", "node"];

    // Act
    let result = parse_args(&args).map_err(|error| error.kind());

    // Assert
    assert_eq!(result, Err(ErrorKind::UnknownArgument));
}

#[test]
fn test_cli_default_deadline_is_180000_ms() {
    // Arrange
    let args = ["list-apps"];

    // Act
    let cli = parse_ok(&args);

    // Assert
    assert_eq!(DEFAULT_DEADLINE_MS, 180_000);
    assert_eq!(cli.deadline_ms, 180_000);
    assert_eq!(cli.attachment_dir, None);
    assert!(!cli.json);
}

#[test]
fn test_cli_common_flags_parse_into_cli_and_arguments() {
    // Arrange
    let args = [
        "get-app-state",
        "--pid",
        "42",
        "--rect-json",
        "{\"x\":1,\"y\":2,\"width\":3,\"height\":4}",
        "--additional-window-ids",
        "8,9",
        "--deadline-ms",
        "2500",
        "--attachment-dir",
        "/tmp/shots",
        "--json",
    ];

    // Act
    let cli = parse_ok(&args);
    let invocation = cli
        .command
        .invocation()
        .expect("arguments encode")
        .expect("tool invocation");

    // Assert
    assert_eq!(cli.deadline_ms, 2500);
    assert_eq!(
        cli.attachment_dir,
        Some(std::path::PathBuf::from("/tmp/shots"))
    );
    assert!(cli.json);
    assert_eq!(
        Value::Object(invocation.arguments),
        json!({
            "pid": 42,
            "rect": {"x": 1, "y": 2, "width": 3, "height": 4},
            "additional_window_ids": [8, 9],
        })
    );
}

#[test]
fn test_cli_all_tool_subcommands_build_the_expected_arguments() {
    // Arrange
    let cases: Vec<(&[&str], &str, Value)> = vec![
        (
            &["list-apps", "--running-only", "--include-usage"],
            "list_apps",
            json!({"running_only": true, "include_usage": true}),
        ),
        (
            &["list-windows", "--app", "Ada", "--pid", "42"],
            "list_windows",
            json!({"app": "Ada", "pid": 42}),
        ),
        (
            &["get-window", "--window-id", "7"],
            "get_window",
            json!({"window_id": 7}),
        ),
        (
            &[
                "launch-app",
                "--app",
                "Ada",
                "--wait-for-window",
                "--timeout-ms",
                "100",
            ],
            "launch_app",
            json!({"app": "Ada", "wait_for_window": true, "timeout_ms": 100}),
        ),
        (
            &[
                "get-app-state",
                "--pid",
                "42",
                "--mode",
                "full",
                "--view",
                "interactive",
                "--ax-filter",
                "x",
                "--offset",
                "1",
                "--limit",
                "2",
                "--screenshot-detail",
                "high",
                "--node-delivery",
                "incremental",
                "--disable-diff",
                "--snapshot-id",
                "snap",
                "--window-id",
                "7",
            ],
            "get_app_state",
            json!({
                "pid": 42,
                "mode": "full",
                "view": "interactive",
                "ax_filter": "x",
                "offset": 1,
                "limit": 2,
                "screenshot_detail": "high",
                "node_delivery": "incremental",
                "disable_diff": true,
                "snapshot_id": "snap",
                "window_id": 7,
            }),
        ),
        (
            &[
                "get-window-state",
                "--pid",
                "42",
                "--include-text",
                "--include-screenshot=false",
                "--rect-json",
                "{\"x\":0,\"y\":0,\"width\":1,\"height\":1}",
                "--window-id",
                "7",
                "--screenshot-detail",
                "standard",
            ],
            "get_window_state",
            json!({
                "pid": 42,
                "include_text": true,
                "include_screenshot": false,
                "rect": {"x": 0, "y": 0, "width": 1, "height": 1},
                "window_id": 7,
                "screenshot_detail": "standard",
            }),
        ),
        (
            &["activate-window", "--window-id", "7", "--pid", "42"],
            "activate_window",
            json!({"window_id": 7, "pid": 42}),
        ),
        (
            &[
                "click",
                "--x",
                "1.5",
                "--y",
                "2.5",
                "--index",
                "3",
                "--button",
                "left",
                "--mouse-button",
                "right",
                "--channel",
                "auto",
                "--count",
                "2",
                "--hold-ms",
                "40",
                "--hover-ms",
                "5",
                "--allow-foreground-fallback",
                "--verify-after",
                "--screenshot-id",
                "shot",
                "--snapshot-id",
                "snap",
                "--window-id",
                "7",
            ],
            "click",
            json!({
                "x": 1.5,
                "y": 2.5,
                "index": 3,
                "button": "left",
                "mouse_button": "right",
                "channel": "auto",
                "count": 2,
                "hold_ms": 40,
                "hover_ms": 5,
                "allow_foreground_fallback": true,
                "verify_after": true,
                "screenshot_id": "shot",
                "snapshot_id": "snap",
                "window_id": 7,
            }),
        ),
        (
            &[
                "type-text",
                "--text",
                "hi",
                "--clear",
                "--submit",
                "--activate=false",
                "--index",
                "2",
                "--x",
                "1",
                "--y",
                "2",
            ],
            "type_text",
            json!({
                "text": "hi",
                "clear": true,
                "submit": true,
                "activate": false,
                "index": 2,
                "x": 1.0,
                "y": 2.0,
            }),
        ),
        (
            &["press-key", "--keys", "cmd c", "--activate"],
            "press_key",
            json!({"keys": "cmd c", "activate": true}),
        ),
        (
            &[
                "scroll", "--dx", "1", "--dy", "2", "--index", "3", "--page", "1", "--x", "4",
                "--y", "5",
            ],
            "scroll",
            json!({"dx": 1, "dy": 2, "index": 3, "page": 1, "x": 4.0, "y": 5.0}),
        ),
        (
            &["set-value", "--index", "1", "--value", "v", "--autosubmit"],
            "set_value",
            json!({"index": 1, "value": "v", "autosubmit": true}),
        ),
        (
            &[
                "perform-secondary-action",
                "--index",
                "1",
                "--action",
                "AXShowMenu",
            ],
            "perform_secondary_action",
            json!({"index": 1, "action": "AXShowMenu"}),
        ),
        (
            &[
                "select-text",
                "--index",
                "1",
                "--text",
                "hi",
                "--selection",
                "cursor_before",
                "--length",
                "2",
                "--start",
                "0",
                "--prefix",
                "p",
                "--suffix",
                "s",
            ],
            "select_text",
            json!({
                "index": 1,
                "text": "hi",
                "selection": "cursor_before",
                "length": 2,
                "start": 0,
                "prefix": "p",
                "suffix": "s",
            }),
        ),
        (
            &[
                "drag",
                "--from-x",
                "1",
                "--from-y",
                "2",
                "--to-x",
                "3",
                "--to-y",
                "4",
                "--hold-ms",
                "5",
                "--step-ms",
                "6",
                "--steps",
                "7",
            ],
            "drag",
            json!({
                "from_x": 1.0,
                "from_y": 2.0,
                "to_x": 3.0,
                "to_y": 4.0,
                "hold_ms": 5,
                "step_ms": 6,
                "steps": 7,
            }),
        ),
        (
            &["paste", "--text", "hi", "--format", "md"],
            "paste",
            json!({"text": "hi", "format": "md"}),
        ),
        (
            &[
                "drag-paths",
                "--paths-json",
                "[{\"points\":[[1,2],[3,4]]}]",
                "--abort-if-cursor-in-window",
            ],
            "drag_paths",
            json!({
                "paths": [{"points": [[1, 2], [3, 4]]}],
                "abort_if_cursor_in_window": true,
            }),
        ),
        (
            &["subscribe-system-state", "--app", "Ada", "--pid", "42"],
            "subscribe_system_state",
            json!({"app": "Ada", "pid": 42}),
        ),
        (
            &["get-system-state", "--subscription-id", "sub"],
            "get_system_state",
            json!({"subscription_id": "sub"}),
        ),
        (
            &["unsubscribe-system-state", "--subscription-id", "sub"],
            "unsubscribe_system_state",
            json!({"subscription_id": "sub"}),
        ),
    ];

    // Act
    assert_invocation_table(&cases);

    // Assert
    assert_eq!(cases.len(), 20);
}

#[test]
fn test_cli_debug_tap_invocation_matches_feature() {
    // Arrange
    assert_debug_tap_invocation();

    // Assert
    assert_eq!(
        cu_core::tools::debug_tap::available(),
        cu_core::tools::registry::active_methods().contains(&"debug_tap")
    );
}

#[test]
fn test_cli_missing_required_argument_returns_missing_required_error() {
    // Arrange
    let args = ["get-window"];

    // Act
    let result = parse_args(&args).map_err(|error| error.kind());

    // Assert
    assert_eq!(result, Err(ErrorKind::MissingRequiredArgument));
}

#[test]
fn test_cli_invalid_json_flag_returns_value_validation_error() {
    // Arrange
    let args = ["get-app-state", "--rect-json", "{bad"];

    // Act
    let result = parse_args(&args).map_err(|error| error.kind());

    // Assert
    assert_eq!(result, Err(ErrorKind::ValueValidation));
}

#[test]
fn test_cli_verbs_and_recording_commands_have_no_invoke_invocation() {
    // Arrange
    let commands = [
        parse_ok(&["service"]),
        parse_ok(&["mcp"]),
        parse_ok(&["update"]),
        parse_ok(&["session"]),
        parse_ok(&["event-stream-start", "--consent"]),
        parse_ok(&["event-stream-status"]),
        parse_ok(&["event-stream-stop"]),
        parse_ok(&["event-stream-start-task", "--consent"]),
    ];

    // Act
    let invocations: Vec<Option<super::command::Invocation>> = commands
        .iter()
        .map(|cli| cli.command.invocation().expect("encodes"))
        .collect();

    // Assert
    assert!(invocations.iter().all(Option::is_none));
}

#[test]
fn test_cli_consent_requested_and_recording_classification() {
    // Arrange
    let start = parse_ok(&["event-stream-start", "--consent"]);
    let start_without = parse_ok(&["event-stream-start"]);
    let start_task = parse_ok(&["event-stream-start-task"]);
    let status = parse_ok(&["event-stream-status"]);
    let list_apps = parse_ok(&["list-apps"]);

    // Act
    let flags = (
        start.command.consent_requested(),
        start_without.command.consent_requested(),
        start_task.command.consent_requested(),
        status.command.is_recording(),
        list_apps.command.is_recording(),
    );

    // Assert
    assert_eq!(flags, (true, false, false, true, false));
    assert_eq!(status.command.tool_name(), Some("event_stream_status"));
}

#[test]
fn test_command_common_merged_with_inherits_and_overrides() {
    // Arrange
    let session = Common {
        deadline_ms: 500,
        attachment_dir: Some(std::path::PathBuf::from("/tmp/session")),
        json: false,
    };
    let line_defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: true,
    };
    let line_override = Common {
        deadline_ms: 900,
        attachment_dir: Some(std::path::PathBuf::from("/tmp/line")),
        json: false,
    };

    // Act
    let inherited = session.merged_with(&line_defaults);
    let overridden = session.merged_with(&line_override);

    // Assert
    assert_eq!(inherited.deadline_ms, 500);
    assert_eq!(
        inherited.attachment_dir,
        Some(std::path::PathBuf::from("/tmp/session"))
    );
    assert!(inherited.json);
    assert_eq!(overridden.deadline_ms, 900);
    assert_eq!(
        overridden.attachment_dir,
        Some(std::path::PathBuf::from("/tmp/line"))
    );
    assert!(!overridden.json);
}

#[test]
fn test_cli_to_arguments_removes_nulls_and_handles_non_object() {
    // Arrange
    let nulls = json!({"keep": true, "drop": null, "nested": {"x": 1}});
    let array = json!([1, 2, 3]);

    // Act
    let filtered = to_arguments(&nulls).expect("filtered object");
    let non_object = to_arguments(&array).expect("non-object");

    // Assert
    assert_eq!(filtered.get("keep"), Some(&json!(true)));
    assert_eq!(filtered.get("drop"), None);
    assert_eq!(filtered.get("nested"), Some(&json!({"x": 1})));
    assert_eq!(non_object, Map::new());
}

#[test]
fn test_cli_to_arguments_encoding_failure_returns_arguments_encode() {
    // Arrange: a non-string map key fails JSON serialization.
    let map = std::collections::HashMap::from([((1_u8, 2_u8), 3_u8)]);

    // Act
    let result = to_arguments(&map);

    // Assert
    assert_eq!(result, Err(RunError::ArgumentsEncode));
}

#[test]
fn test_dispatch_tool_call_writes_compact_json_and_passes_deadline() {
    // Arrange
    let mut client = MockCommandClient::new();
    let value = json!({"ok": true, "apps": []});
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: arguments(&[("running_only", json!(true))]),
            deadline_ms: Some(500),
        },
        ToolReply::value_only(value.clone()),
    );

    // Act
    let (result, out, err, _state) = run_tool(
        &[
            "list-apps",
            "--running-only",
            "--json",
            "--deadline-ms",
            "500",
        ],
        &mut client,
        false,
        "",
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, format!("{value}\n"));
    assert_eq!(err, "");
}

#[test]
fn test_dispatch_tool_call_writes_pretty_json_without_json_flag() {
    // Arrange
    let mut client = MockCommandClient::new();
    let value = json!({"ok": true});
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(value.clone()),
    );

    // Act
    let (result, out, err, _state) = run_tool(&["list-apps"], &mut client, false, "");

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, format!("{value:#}\n"));
    assert_eq!(err, "");
}

#[test]
fn test_dispatch_tool_client_error_returns_client_failure() {
    // Arrange
    let mut client = MockCommandClient::new();
    let error = ClientError::unavailable("down");
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        }))
        .times(1)
        .returning(move |_| Err(error.clone()));

    // Act
    let (result, out, err, _state) = run_tool(&["list-apps"], &mut client, false, "");

    // Assert
    assert_eq!(
        result,
        Err(RunError::Client(ClientError::unavailable("down")))
    );
    assert_eq!(out, "");
    assert_eq!(err, "");
}

#[test]
fn test_dispatch_tool_failure_value_prints_and_returns_tool_failed() {
    // Arrange
    let mut client = MockCommandClient::new();
    let value = json!({"ok": false, "error": "bad args"});
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(value.clone()),
    );

    // Act
    let (result, out, _err, _state) = run_tool(&["list-apps", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(result, Err(RunError::ToolFailed("bad args".to_owned())));
    assert_eq!(out, format!("{value}\n"));
}

#[test]
fn test_dispatch_tool_failure_without_error_uses_default_text() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(json!({"ok": false})),
    );

    // Act
    let (result, _out, _err, _state) = run_tool(&["list-apps", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(
        result,
        Err(RunError::ToolFailed("tool call failed".to_owned()))
    );
}

#[test]
fn test_dispatch_tool_without_ok_field_succeeds() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(json!({"x": 1})),
    );

    // Act
    let (result, out, _err, _state) = run_tool(&["list-apps", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"x\":1}\n");
}

#[test]
fn test_dispatch_attachment_dir_writes_image_files_and_prints_paths() -> Result<(), RunError> {
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let shot = cu_core::attachment::top_level("aGVsbG8=", Some("shot")).expect("attachment");
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments: vec![shot],
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, out, err, _state) = run_tool(
        &["list-apps", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    let written = dir.path().join("screenshot.jpg");
    assert_eq!(result, Ok(()));
    assert_eq!(err, "");
    assert_eq!(
        std::fs::read(&written).expect("read attachment"),
        b"hello".to_vec()
    );
    assert!(out.starts_with(&format!("{}\n", written.display())));
    assert!(out.contains("{\n  \"ok\": true\n}"));
    Ok(())
}

#[test]
fn test_dispatch_attachment_dir_json_includes_attachment_files() -> Result<(), RunError> {
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let shot = cu_core::attachment::top_level("aGVsbG8=", Some("shot")).expect("attachment");
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments: vec![shot],
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, out, err, _state) = run_tool(
        &["list-apps", "--json", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    let written = dir.path().join("screenshot.jpg");
    let parsed: Value = serde_json::from_str(&out).expect("json output");
    assert_eq!(result, Ok(()));
    assert_eq!(err, "");
    assert_eq!(parsed["ok"], json!(true));
    assert_eq!(
        parsed["attachment_files"],
        json!([written.display().to_string()])
    );
    Ok(())
}

#[test]
fn test_dispatch_attachment_dir_skips_non_image_and_names_every_extension() -> Result<(), RunError>
{
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let attachments = vec![
        attachment("plain", "text/plain", "aGVsbG8="),
        attachment("weird:id", "image/jpeg", "aGVsbG8="),
        attachment("", "image/png", "aGVsbG8="),
        attachment("gif", "image/gif", "aGVsbG8="),
        attachment("webp", "image/webp", "aGVsbG8="),
        attachment("raw", "image/tiff", "aGVsbG8="),
    ];
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments,
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, out, _err, _state) = run_tool(
        &["list-apps", "--json", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    let parsed: Value = serde_json::from_str(&out).expect("json output");
    assert_eq!(result, Ok(()));
    assert_eq!(
        parsed["attachment_files"],
        json!([
            dir.path().join("weird_id.jpg").display().to_string(),
            dir.path().join("attachment.png").display().to_string(),
            dir.path().join("gif.gif").display().to_string(),
            dir.path().join("webp.webp").display().to_string(),
            dir.path().join("raw.img").display().to_string(),
        ])
    );
    assert!(!dir.path().join("plain.jpg").exists());
    Ok(())
}

#[test]
fn test_dispatch_attachment_dir_invalid_base64_returns_attachment_error() -> Result<(), RunError> {
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments: vec![attachment("bad", "image/jpeg", "not-base64!")],
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, _out, _err, _state) = run_tool(
        &["list-apps", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    assert_eq!(
        result,
        Err(RunError::Attachment(
            "invalid base64 for attachment bad".to_owned()
        ))
    );
    Ok(())
}

#[test]
fn test_dispatch_attachment_dir_create_failure_returns_attachment_error() -> Result<(), RunError> {
    // Arrange
    let root = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let blocker = root.path().join("blocker");
    std::fs::write(&blocker, b"not a directory").map_err(|error| RunError::Output(error.kind()))?;
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments: vec![attachment("name", "image/jpeg", "aGVsbG8=")],
        },
    );
    let dir_arg = blocker.to_string_lossy().into_owned();

    // Act
    let (result, _out, _err, _state) = run_tool(
        &["list-apps", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    assert!(matches!(
        result,
        Err(RunError::Attachment(message)) if message.starts_with("cannot create attachment directory: ")
    ));
    Ok(())
}

#[test]
fn test_dispatch_attachment_dir_write_failure_returns_attachment_error() -> Result<(), RunError> {
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    std::fs::create_dir(dir.path().join("name.jpg"))
        .map_err(|error| RunError::Output(error.kind()))?;
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: json!({"ok": true}),
            attachments: vec![attachment("name", "image/jpeg", "aGVsbG8=")],
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, _out, _err, _state) = run_tool(
        &["list-apps", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    assert!(matches!(
        result,
        Err(RunError::Attachment(message)) if message.starts_with("cannot write attachment file: ")
    ));
    Ok(())
}

#[test]
fn test_dispatch_output_write_failure_returns_output_error() {
    // Arrange
    let cli = parse_ok(&["list-apps", "--json"]);
    let common = cli.common();
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(json!({"ok": true})),
    );
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout: &mut [u8] = &mut [];
    let mut stderr = Vec::new();
    let mut state = SessionState::default();

    // Act
    let result = {
        let mut io = Io {
            stdin: &mut stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
            is_tty: false,
        };
        super::dispatch::execute_tool(&cli.command, &common, &mut client, &mut state, &mut io)
    };

    // Assert
    assert_eq!(result, Err(RunError::Output(io::ErrorKind::WriteZero)));
}

#[test]
fn test_dispatch_recording_status_calls_admin_without_consent() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.status",
        Map::new(),
        ToolReply::value_only(json!({"ok": true, "state": "idle"})),
    );

    // Act
    let (result, out, err, _state) =
        run_tool(&["event-stream-status", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"ok\":true,\"state\":\"idle\"}\n");
    assert_eq!(err, "");
}

#[test]
fn test_dispatch_recording_start_with_consent_flag_remembers_session() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.start",
        arguments(&[("consent", json!(true))]),
        ToolReply::value_only(json!({"ok": true, "session_id": "rec-1"})),
    );

    // Act
    let (result, out, err, state) = run_tool(
        &["event-stream-start", "--consent", "--json"],
        &mut client,
        false,
        "",
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"ok\":true,\"session_id\":\"rec-1\"}\n");
    assert_eq!(err, "");
    assert_eq!(state.recording_session.as_deref(), Some("rec-1"));
}

#[test]
fn test_dispatch_recording_start_task_sets_task_only() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.start",
        arguments(&[("consent", json!(true)), ("task_only", json!(true))]),
        ToolReply::value_only(json!({"ok": true})),
    );

    // Act
    let (result, _out, _err, state) = run_tool(
        &["event-stream-start-task", "--consent", "--json"],
        &mut client,
        false,
        "",
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(state.recording_session, None);
}

#[test]
fn test_dispatch_recording_start_without_consent_forwards_nothing() {
    // Arrange: no expectations means any forwarded call fails the test.
    let mut client = MockCommandClient::new();

    // Act
    let (result, out, err, state) =
        run_tool(&["event-stream-start", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(result, Err(RunError::ConsentDenied));
    assert_eq!(out, "");
    assert_eq!(err, "");
    assert_eq!(state.recording_session, None);
}

#[test]
fn test_dispatch_recording_start_tty_decline_forwards_nothing() {
    // Arrange
    let mut client = MockCommandClient::new();

    // Act
    let (result, out, err, _state) =
        run_tool(&["event-stream-start", "--json"], &mut client, true, "n\n");

    // Assert
    assert_eq!(result, Err(RunError::ConsentDenied));
    assert_eq!(out, "");
    assert_eq!(
        err,
        format!("{CONSENT_PROMPT_PREFIX}event_stream_start{CONSENT_PROMPT_SUFFIX}")
    );
}

#[test]
fn test_dispatch_recording_start_tty_accept_forwards_with_consent() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.start",
        arguments(&[("consent", json!(true))]),
        ToolReply::value_only(json!({"ok": true})),
    );

    // Act
    let (result, _out, err, _state) = run_tool(
        &["event-stream-start", "--json"],
        &mut client,
        true,
        "YES\n",
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        err,
        format!("{CONSENT_PROMPT_PREFIX}event_stream_start{CONSENT_PROMPT_SUFFIX}")
    );
}

#[test]
fn test_dispatch_recording_start_tty_eof_declines() {
    // Arrange
    let mut client = MockCommandClient::new();

    // Act
    let (result, _out, _err, _state) = run_tool(&["event-stream-start"], &mut client, true, "");

    // Assert
    assert_eq!(result, Err(RunError::ConsentDenied));
}

#[test]
fn test_dispatch_recording_stop_uses_remembered_session_id() {
    // Arrange
    let cli_start = parse_ok(&["event-stream-start", "--consent", "--json"]);
    let cli_stop = parse_ok(&["event-stream-stop", "--json"]);
    let common = cli_start.common();
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.start",
        arguments(&[("consent", json!(true))]),
        ToolReply::value_only(json!({"ok": true, "session_id": "rec-1"})),
    );
    expect_admin_once(
        &mut client,
        "recording.stop",
        arguments(&[("session_id", json!("rec-1"))]),
        ToolReply::value_only(json!({"ok": true})),
    );
    let mut state = SessionState::default();
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    // Act
    let mut io = Io {
        stdin: &mut stdin,
        stdout: &mut stdout,
        stderr: &mut stderr,
        is_tty: false,
    };
    let first = super::dispatch::execute_tool(
        &cli_start.command,
        &common,
        &mut client,
        &mut state,
        &mut io,
    );
    let second =
        super::dispatch::execute_tool(&cli_stop.command, &common, &mut client, &mut state, &mut io);

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(state.recording_session.as_deref(), Some("rec-1"));
}

#[test]
fn test_dispatch_recording_stop_without_session_forwards_empty_args() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_admin_once(
        &mut client,
        "recording.stop",
        Map::new(),
        ToolReply::value_only(json!({"ok": true})),
    );

    // Act
    let (result, _out, _err, _state) =
        run_tool(&["event-stream-stop", "--json"], &mut client, false, "");

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_dispatch_recording_unknown_tool_returns_session_command() {
    // Arrange
    let mut client = MockCommandClient::new();
    let mut state = SessionState::default();
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut io = Io {
        stdin: &mut stdin,
        stdout: &mut stdout,
        stderr: &mut stderr,
        is_tty: false,
    };

    // Act
    let result =
        super::dispatch::execute_recording("bogus", true, &mut client, &mut state, &mut io);

    // Assert
    assert_eq!(
        result,
        Err(RunError::SessionCommand(
            "unknown recording tool: bogus".to_owned()
        ))
    );
}

#[test]
fn test_grant_consent_flag_and_non_tty_and_tty_answers() {
    // Arrange
    let mut input = Cursor::new(b"y\n".to_vec());
    let mut prompt = Vec::new();

    // Act
    let flag = grant_consent("event_stream_start", true, false, &mut input, &mut prompt);
    let non_tty = grant_consent("event_stream_start", false, false, &mut input, &mut prompt);
    let accepted = grant_consent("event_stream_start", false, true, &mut input, &mut prompt);

    // Assert
    assert_eq!((flag, non_tty, accepted), (Ok(true), Ok(false), Ok(true)));
    assert!(prompt.starts_with(CONSENT_PROMPT_PREFIX.as_bytes()));
}

#[test]
fn test_grant_consent_tty_prompt_write_failure_returns_output_error() {
    // Arrange
    let mut input = Cursor::new(b"y\n".to_vec());
    let mut prompt: &mut [u8] = &mut [];

    // Act
    let result = grant_consent("event_stream_start", false, true, &mut input, &mut prompt);

    // Assert
    assert_eq!(result, Err(RunError::Output(io::ErrorKind::WriteZero)));
}

#[test]
fn test_grant_consent_tty_input_failure_returns_input_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("write-only.in");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    let mut input = io::BufReader::new(file);
    let mut prompt = Vec::new();

    // Act
    let result = grant_consent("event_stream_start", false, true, &mut input, &mut prompt);

    // Assert
    assert!(matches!(result, Err(RunError::Input(_))));
    Ok(())
}

#[test]
fn test_session_executes_lines_in_order_over_one_client() {
    // Arrange
    let mut client = MockCommandClient::new();
    let mut sequence = mockall::Sequence::new();
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        }))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true, "n": 1}))));
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "list_windows".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        }))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true, "n": 2}))));
    let defaults = parse_ok(&["session", "--json"]).common();

    // Act
    let (result, out, err) =
        run_session_lines(&defaults, &mut client, "list-apps\n\nlist-windows\n", false);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"n\":1,\"ok\":true}\n{\"n\":2,\"ok\":true}\n");
    assert_eq!(err, "");
}

#[test]
fn test_session_inherits_flags_and_honors_line_overrides() {
    // Arrange
    let dir = tempfile::TempDir::new().expect("tempdir");
    let defaults = Common {
        deadline_ms: 500,
        attachment_dir: Some(dir.path().to_path_buf()),
        json: true,
    };
    let mut client = MockCommandClient::new();
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(500),
        }))
        .times(1)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true}))));
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "list_windows".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(900),
        }))
        .times(1)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true}))));

    // Act
    let (result, out, err) = run_session_lines(
        &defaults,
        &mut client,
        "list-apps\nlist-windows --deadline-ms 900\n",
        false,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"ok\":true}\n{\"ok\":true}\n");
    assert_eq!(err, "");
}

#[test]
fn test_session_handles_quoted_arguments() {
    // Arrange
    let mut client = MockCommandClient::new();
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "get_app_state".to_owned(),
            arguments: arguments(&[("ax_filter", json!("hello world"))]),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        }))
        .times(1)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true}))));
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: true,
    };

    // Act
    let (result, out, err) = run_session_lines(
        &defaults,
        &mut client,
        "get-app-state --ax-filter \"hello world\"\n",
        false,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "{\"ok\":true}\n");
    assert_eq!(err, "");
}

#[test]
fn test_session_single_quotes_preserve_spaces() {
    // Arrange
    let mut client = MockCommandClient::new();
    client
        .expect_call_tool()
        .with(eq(ToolCall {
            method: "get_app_state".to_owned(),
            arguments: arguments(&[("ax_filter", json!("a b"))]),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        }))
        .times(1)
        .returning(|_| Ok(ToolReply::value_only(json!({"ok": true}))));
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: true,
    };

    // Act
    let (result, _out, _err) = run_session_lines(
        &defaults,
        &mut client,
        "get-app-state --ax-filter 'a b'\n",
        false,
    );

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_session_recording_start_and_stop_share_remembered_session() {
    // Arrange
    let mut client = MockCommandClient::new();
    let mut sequence = mockall::Sequence::new();
    client
        .expect_call_admin()
        .with(
            eq("recording.start".to_owned()),
            eq(arguments(&[("consent", json!(true))])),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| {
            Ok(ToolReply::value_only(
                json!({"ok": true, "session_id": "rec-9"}),
            ))
        });
    client
        .expect_call_admin()
        .with(
            eq("recording.stop".to_owned()),
            eq(arguments(&[("session_id", json!("rec-9"))])),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(ToolReply::value_only(json!({"ok": true}))));
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: true,
    };

    // Act
    let (result, out, _err) = run_session_lines(
        &defaults,
        &mut client,
        "event-stream-start --consent\nevent-stream-stop\n",
        false,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        out,
        "{\"ok\":true,\"session_id\":\"rec-9\"}\n{\"ok\":true}\n"
    );
}

#[test]
fn test_session_rejects_service_verb() {
    // Arrange
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let (result, _out, _err) = run_session_lines(&defaults, &mut client, "service\n", false);

    // Assert
    assert!(
        matches!(result, Err(RunError::SessionCommand(message)) if message.contains("service"))
    );
}

#[test]
fn test_session_rejects_mcp_update_and_nested_session() {
    // Arrange
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let mcp = run_session_lines(&defaults, &mut client, "mcp\n", false).0;
    let update = run_session_lines(&defaults, &mut client, "update\n", false).0;
    let nested = run_session_lines(&defaults, &mut client, "session\n", false).0;

    // Assert
    assert!(matches!(mcp, Err(RunError::SessionCommand(_))));
    assert!(matches!(update, Err(RunError::SessionCommand(_))));
    assert!(matches!(nested, Err(RunError::SessionCommand(_))));
}

#[test]
fn test_session_parse_error_returns_usage_with_exit_code_2() {
    // Arrange
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let (result, _out, _err) = run_session_lines(&defaults, &mut client, "bogus-command\n", false);

    // Assert
    assert_eq!(
        result.as_ref().map_err(RunError::exit_code),
        Err(EXIT_USAGE)
    );
    assert!(matches!(result, Err(RunError::Usage(_))));
}

#[test]
fn test_session_unterminated_quote_returns_usage() {
    // Arrange
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let (result, _out, _err) = run_session_lines(
        &defaults,
        &mut client,
        "list-apps --app \"unterminated\n",
        false,
    );

    // Assert
    assert_eq!(
        result,
        Err(RunError::Usage(
            "unterminated quote in session line".to_owned()
        ))
    );
}

#[test]
fn test_session_input_read_failure_returns_input_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("write-only.in");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    let mut input = io::BufReader::new(file);
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let result = {
        let mut io = Io {
            stdin: &mut input,
            stdout: &mut stdout,
            stderr: &mut stderr,
            is_tty: false,
        };
        run_session(&defaults, &mut client, &mut io)
    };

    // Assert
    assert!(matches!(result, Err(RunError::Input(_))));
    Ok(())
}

#[test]
fn test_session_tool_failure_stops_before_later_lines() {
    // Arrange
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply::value_only(json!({"ok": false, "error": "nope"})),
    );
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: true,
    };

    // Act
    let (result, out, _err) =
        run_session_lines(&defaults, &mut client, "list-apps\nlist-windows\n", false);

    // Assert
    assert_eq!(result, Err(RunError::ToolFailed("nope".to_owned())));
    assert_eq!(out, "{\"error\":\"nope\",\"ok\":false}\n");
}

#[test]
fn test_session_empty_input_returns_ok_without_output() {
    // Arrange
    let mut client = MockCommandClient::new();
    let defaults = Common {
        deadline_ms: DEFAULT_DEADLINE_MS,
        attachment_dir: None,
        json: false,
    };

    // Act
    let (result, out, err) = run_session_lines(&defaults, &mut client, "", false);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, "");
    assert_eq!(err, "");
}

#[test]
fn test_tokenize_line_handles_whitespace_quotes_and_unterminated() {
    // Arrange
    let plain = "list-apps --app Ada";
    let quoted = "get-app-state --ax-filter \"a b\" --view 'compact'";
    let unterminated = "list-apps --app 'oops";

    // Act
    let tokens = tokenize_line(plain);
    let quoted_tokens = tokenize_line(quoted);
    let error = tokenize_line(unterminated);

    // Assert
    assert_eq!(
        tokens,
        Ok(vec![
            "list-apps".to_owned(),
            "--app".to_owned(),
            "Ada".to_owned()
        ])
    );
    assert_eq!(
        quoted_tokens,
        Ok(vec![
            "get-app-state".to_owned(),
            "--ax-filter".to_owned(),
            "a b".to_owned(),
            "--view".to_owned(),
            "compact".to_owned(),
        ])
    );
    assert!(matches!(error, Err(RunError::Usage(_))));
}

#[test]
fn test_tokenize_line_skips_pure_whitespace_and_keeps_empty_quotes() {
    // Arrange
    let whitespace = "   \t  ";
    let empty_quotes = "list-apps --app \"\"";

    // Act
    let tokens = tokenize_line(whitespace);
    let empty = tokenize_line(empty_quotes);

    // Assert
    assert_eq!(tokens, Ok(Vec::<String>::new()));
    assert_eq!(
        empty,
        Ok(vec![
            "list-apps".to_owned(),
            "--app".to_owned(),
            String::new(),
        ])
    );
}

#[test]
fn test_run_error_display_and_exit_codes() {
    // Arrange
    let errors = [
        RunError::Server(crate::server::ServerError::AlreadyRunning),
        RunError::Client(ClientError::unavailable("down")),
        RunError::McpExit(3),
        RunError::Update(cu_core::update::UpdateError::NotPrepared),
        RunError::Output(io::ErrorKind::WriteZero),
        RunError::Input(io::ErrorKind::InvalidData),
        RunError::ConsentDenied,
        RunError::ToolFailed("bad".to_owned()),
        RunError::Attachment("bad".to_owned()),
        RunError::Usage("bad usage".to_owned()),
        RunError::SessionCommand("not allowed".to_owned()),
        RunError::ArgumentsEncode,
    ];

    // Act
    let codes: Vec<u8> = errors.iter().map(RunError::exit_code).collect();

    // Assert
    assert_eq!(
        errors.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec![
            "already running: the single-instance lock is held by another instance".to_owned(),
            "client failed: unavailable: down".to_owned(),
            "mcp front-end exited with status 3".to_owned(),
            "update failed: no prepared update exists".to_owned(),
            "output failed: WriteZero".to_owned(),
            "input failed: InvalidData".to_owned(),
            "recording consent denied".to_owned(),
            "tool failed: bad".to_owned(),
            "attachment error: bad".to_owned(),
            "bad usage".to_owned(),
            "not allowed".to_owned(),
            "could not encode the tool arguments".to_owned(),
        ]
    );
    assert_eq!(codes, vec![1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1]);
}

#[test]
fn test_dispatch_attachment_dir_json_wraps_non_object_value() -> Result<(), RunError> {
    // Arrange
    let dir = tempfile::TempDir::new().map_err(|error| RunError::Output(error.kind()))?;
    let mut client = MockCommandClient::new();
    expect_tool_once(
        &mut client,
        ToolCall {
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: Some(DEFAULT_DEADLINE_MS),
        },
        ToolReply {
            value: Value::Null,
            attachments: vec![attachment("shot", "image/png", "aGVsbG8=")],
        },
    );
    let dir_arg = dir.path().to_string_lossy().into_owned();

    // Act
    let (result, out, _err, _state) = run_tool(
        &["list-apps", "--json", "--attachment-dir", &dir_arg],
        &mut client,
        false,
        "",
    );

    // Assert
    let parsed: Value = serde_json::from_str(&out).expect("json output");
    assert_eq!(result, Ok(()));
    assert_eq!(parsed["value"], Value::Null);
    assert_eq!(
        parsed["attachment_files"],
        json!([dir.path().join("shot.png").display().to_string()])
    );
    Ok(())
}
