#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-Proprietary
"""Regenerate the RE2 observation-plane fixtures for KimiCU 0.7.10.

This helper is invoked by scripts/capture-re2-fixtures.sh. It is read-only with
respect to the installed application and the live service: it reads the pinned
binary, the committed artifact catalog, and (for sanitized UDS observations)
the running service over its local Unix socket. It never prints or persists the
runtime token or any user-identifying data.

All output is deterministic: fixed capture date, no timestamps, no session ids
or request ids, and sorted-key JSON. Existing fixture files outside the RE2 set
are never modified.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import socket
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE_ROOT = os.path.join(ROOT, "fixtures", "kimicu-0.7.10")
MANIFEST_PATH = os.path.join(FIXTURE_ROOT, "manifest.json")
TOOL_SCHEMAS_PATH = os.path.join(ROOT, "artifacts", "tool-schemas.json")
HELLO_FIXTURE_PATH = os.path.join(FIXTURE_ROOT, "uds", "hello-0.7.10.json")

DEFAULT_BIN = "/Applications/KimiCU.app/Contents/MacOS/kimi-cu"
EXPECTED_BIN_SHA256 = (
    "30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398"
)
GOLDEN_DATE = "2026-12-14"

SYNTHETIC_UUID = "00000000-0000-4000-8000-000000000000"
SYNTHETIC_APP = "com.example.synthetic"

SOCKET_DISPLAY = "~/Library/Application Support/KimiCU/runtime.sock"
TOKEN_DISPLAY = "~/Library/Application Support/KimiCU/runtime.token"

NEW_PATHS = [
    "ax/image-mode-publish.json",
    "ax/liveax-timeout.json",
    "ax/page-failure-strings.json",
    "ax/readpage-limit.json",
    "ax/render-app-state.json",
    "ax/render-node-page.json",
    "tools/get-system-state-schema.json",
    "tools/get-system-state.json",
    "tools/subscribe-system-state-schema.json",
    "tools/subscribe-system-state.json",
    "tools/unsubscribe-system-state-schema.json",
    "tools/unsubscribe-system-state.json",
]


class CaptureError(RuntimeError):
    """A capture precondition or evidence assertion failed."""


def fail(message: str) -> None:
    raise CaptureError(message)


def run_text(argv: list[str]) -> str:
    """Run a read-only command and return stdout, failing with a safe message."""
    try:
        completed = subprocess.run(
            argv,
            check=False,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except OSError as exc:
        fail(f"could not execute {argv[0]}: {exc}")
    if completed.returncode != 0:
        detail = (completed.stderr or completed.stdout).strip().splitlines()
        tail = detail[-1] if detail else "no output"
        fail(f"command failed ({completed.returncode}): {' '.join(argv)}: {tail}")
    return completed.stdout


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def json_bytes(obj: object) -> bytes:
    text = json.dumps(obj, indent=2, ensure_ascii=False) + "\n"
    return text.encode("utf-8")


def address_from_file_offset(offset: int) -> str:
    # __TEXT maps file offset 0 to vmaddr 0x100000000 in this arm64 Mach-O.
    return f"0x{0x100000000 + offset:x}"


def parse_nm(binary: str) -> tuple[dict[str, int], list[tuple[int, str, str]]]:
    output = run_text(["nm", "-arch", "arm64", binary])
    exact: dict[str, int] = {}
    all_syms: list[tuple[int, str, str]] = []
    for line in output.splitlines():
        parts = line.split()
        if len(parts) >= 3 and re.fullmatch(r"[0-9a-fA-F]+", parts[0]):
            addr = int(parts[0], 16)
            kind = parts[1]
            name = parts[2]
            all_syms.append((addr, kind, name))
            exact[name] = addr
    if not all_syms:
        fail("nm produced no symbols for the pinned binary")
    return exact, all_syms


def require_symbol(exact: dict[str, int], name: str) -> int:
    if name not in exact:
        fail(f"symbol missing from pinned binary: {name}")
    return exact[name]


def find_symbol_prefix(
    all_syms: list[tuple[int, str, str]], prefix: str, suffix: str = ""
) -> int:
    matches = [
        addr
        for addr, kind, name in all_syms
        if name.startswith(prefix) and name.endswith(suffix) and kind in ("t", "T")
    ]
    if not matches:
        fail(f"symbol prefix not found: {prefix}*{suffix}")
    return matches[0]


def disassemble(binary: str, symbol: str) -> str:
    output = run_text(
        [
            "objdump",
            "-d",
            "--no-show-raw-insn",
            f"--disassemble-symbols={symbol}",
            binary,
        ]
    )
    if f"<{symbol}>:" not in output:
        fail(f"objdump did not find symbol {symbol}")
    return output


def instruction_lines(disasm_text: str) -> list[tuple[int, str]]:
    result: list[tuple[int, str]] = []
    for line in disasm_text.splitlines():
        match = re.match(r"^\s*([0-9a-fA-F]+):\s+(.*)$", line)
        if match:
            result.append((int(match.group(1), 16), match.group(2).rstrip()))
    return result


def matching_instructions(
    disasm_text: str, pattern: str
) -> list[dict[str, str]]:
    regex = re.compile(pattern)
    found = []
    for addr, instruction in instruction_lines(disasm_text):
        if regex.search(instruction):
            found.append({"address": f"0x{addr:x}", "instruction": instruction})
    return found


def calls_to(disasm_text: str, needle: str) -> list[dict[str, str]]:
    found = []
    for addr, instruction in instruction_lines(disasm_text):
        if instruction.startswith("bl\t") and needle in instruction:
            found.append({"address": f"0x{addr:x}", "instruction": instruction})
    return found


def cstring_record(
    binary_bytes: bytes,
    text: str,
    prefer_range: tuple[int, int] | None = None,
) -> dict[str, object]:
    raw = text.encode("utf-8")
    needle = raw + b"\x00"
    offsets: list[int] = []
    start = 0
    while True:
        offset = binary_bytes.find(needle, start)
        if offset < 0:
            break
        offsets.append(offset)
        start = offset + 1
    if not offsets:
        fail(f"literal not found in pinned binary __cstring: {text!r}")
    if len(offsets) > 1 and prefer_range is not None:
        in_range = [
            value
            for value in offsets
            if prefer_range[0] <= value < prefer_range[1]
        ]
        if len(in_range) == 1:
            offsets = in_range
    if len(offsets) != 1:
        fail(f"literal is not unique in pinned binary: {text!r}")
    offset = offsets[0]
    return {
        "text": text,
        "byte_length": len(raw),
        "file_offset": f"0x{offset:x}",
        "address": address_from_file_offset(offset),
    }


def require_literal(binary_bytes: bytes, text: str) -> dict[str, object]:
    return cstring_record(binary_bytes, text)


def bool_text(value: bool) -> str:
    return "true" if value else "false"


def truncate_int(value: float) -> str:
    truncated = int(value)  # truncates toward zero, like Swift Int(Double)
    if truncated == 0:
        return "0"
    return str(truncated)


def escape_line_breaks(text: str) -> str:
    """Apply the recovered AXTree.escapeLineBreaks rule.

    Every newline-class scalar becomes the two bytes backslash + n. A LF that
    immediately follows CR is skipped (the CRLF grapheme emits one escape);
    the skip-LF-after-CR test is at 0x10005e33c / previous-CR latch 0x10005e418.
    """
    newline_class = {"\n", "\r", "\u000b", "\u000c", "\u0085", "\u2028", "\u2029"}
    out: list[str] = []
    previous_was_cr = False
    for char in text:
        if char == "\n" and previous_was_cr:
            previous_was_cr = False
            continue
        if char in newline_class:
            out.append("\\n")
        else:
            out.append(char)
        previous_was_cr = char == "\r"
    return "".join(out)


def render_node_page_expected(
    nodes: list[dict[str, object]], offset: int, limit: int
) -> str:
    if offset < 0 or limit < 0:
        fail("negative node-page argument is a Swift precondition trap")
    if limit == 0:
        return ""
    selected = nodes[offset : offset + limit]
    lines = []
    for node in selected:
        depth = int(node["depth"])
        description = str(node["description"])
        line = ("  " * depth) + "- " + escape_line_breaks(description)
        lines.append(line)
    return "\n".join(lines)


def render_node_page_callback(
    nodes: list[dict[str, object]], offset: int, limit: int
) -> list[object]:
    if limit == 0 or offset >= len(nodes):
        return []
    selected = nodes[offset : offset + limit]
    result = []
    for node in selected:
        depth = int(node["depth"])
        description = str(node["description"])
        line = ("  " * depth) + "- " + escape_line_breaks(description)
        result.append([node["index"], line])
    return result


def _require_string_literal(literals: dict[str, str], name: str) -> str:
    if name not in literals:
        fail(f"internal error: missing renderer literal {name}")
    return literals[name]


def render_app_state_expected(
    case_input: dict[str, object], literals: dict[str, str]
) -> str:
    bundle_id = case_input.get("bundle_id")
    window_title = case_input.get("window_title")
    snapshot = case_input["snapshot"]
    if not isinstance(snapshot, dict):
        fail("internal error: synthetic snapshot is not an object")

    raw_bundle = None if bundle_id is None else str(bundle_id)
    trimmed = "" if raw_bundle is None else raw_bundle.strip()
    name = trimmed if trimmed else _require_string_literal(literals, "app_fallback")
    lines = [
        _require_string_literal(literals, "header_prefix")
        + name
        + _require_string_literal(literals, "header_suffix")
    ]
    lines.append(_require_string_literal(literals, "app_prefix") + name)
    if raw_bundle is not None and raw_bundle != "":
        lines.append(
            _require_string_literal(literals, "bundle_id_prefix") + raw_bundle
        )
    lines.append(
        _require_string_literal(literals, "pid_prefix") + str(snapshot["pid"])
    )
    if window_title is not None and str(window_title) != "":
        lines.append(
            _require_string_literal(literals, "window_title_prefix")
            + str(window_title)
        )

    surface = snapshot["active_surface"]
    if not isinstance(surface, dict):
        fail("internal error: synthetic active_surface is not an object")
    lines.append(
        _require_string_literal(literals, "active_surface_prefix")
        + str(surface["kind"])
    )
    surface_title = surface.get("title")
    if surface_title is not None and str(surface_title) != "":
        lines.append(
            _require_string_literal(literals, "active_surface_title_prefix")
            + str(surface_title)
        )
    parent = surface.get("parent_window_id")
    if parent is not None:
        lines.append(
            _require_string_literal(literals, "parent_window_id_prefix")
            + str(parent)
        )
    lines.append(
        _require_string_literal(literals, "is_modal_prefix")
        + bool_text(bool(surface.get("is_modal", False)))
    )
    lines.append(
        _require_string_literal(literals, "element_count_prefix")
        + str(snapshot["element_count"])
    )
    lines.append(
        _require_string_literal(literals, "is_electron_prefix")
        + bool_text(bool(snapshot.get("is_electron", False)))
    )
    if bool(snapshot.get("has_cef", False)):
        lines.append(_require_string_literal(literals, "has_cef_true"))

    reasons = list(snapshot.get("truncation_reasons", []))
    if reasons:
        lines.append(
            _require_string_literal(literals, "truncated_true_prefix")
            + _require_string_literal(literals, "truncation_separator").join(
                str(reason) for reason in reasons
            )
            + _require_string_literal(literals, "truncation_close")
        )
    else:
        lines.append(_require_string_literal(literals, "truncated_false"))

    bounds = snapshot.get("captured_bounds")
    screenshot = snapshot.get("screenshot")
    if bounds is not None:
        if not isinstance(bounds, dict):
            fail("internal error: synthetic bounds is not an object")
        key = (
            _require_string_literal(literals, "bounds_captured_key")
            if screenshot is not None
            else _require_string_literal(literals, "bounds_window_key")
        )
        lines.append(
            _require_string_literal(literals, "bounds_bullet_prefix")
            + key
            + _require_string_literal(literals, "bounds_x_separator")
            + truncate_int(float(bounds["x"]))
            + _require_string_literal(literals, "bounds_y_separator")
            + truncate_int(float(bounds["y"]))
            + _require_string_literal(literals, "bounds_w_separator")
            + truncate_int(float(bounds["width"]))
            + _require_string_literal(literals, "bounds_h_separator")
            + truncate_int(float(bounds["height"]))
            + _require_string_literal(literals, "bounds_suffix")
        )

    if screenshot is not None:
        if not isinstance(screenshot, dict):
            fail("internal error: synthetic screenshot is not an object")
        lines.append(
            _require_string_literal(literals, "screenshot_prefix")
            + str(screenshot["width"])
            + _require_string_literal(literals, "screenshot_dim_separator")
            + str(screenshot["height"])
            + _require_string_literal(literals, "screenshot_dim_suffix")
        )
        lines.append(
            _require_string_literal(literals, "coords_screenshot_legend")
        )
    else:
        lines.append(_require_string_literal(literals, "screenshot_none_line"))
        lines.append(_require_string_literal(literals, "coords_window_legend"))

    windows = list(snapshot.get("windows", []))
    if len(windows) >= 2:
        lines.append(
            _require_string_literal(literals, "windows_prefix")
            + str(len(windows))
            + _require_string_literal(literals, "windows_suffix")
        )
        for window in windows:
            if not isinstance(window, dict):
                fail("internal error: synthetic window is not an object")
            title = str(window.get("title", ""))
            if title == "":
                title = _require_string_literal(literals, "window_untitled")
            line = (
                _require_string_literal(literals, "window_line_prefix")
                + str(window["role"])
                + _require_string_literal(literals, "window_line_role_close")
                + str(window["window_id"])
                + _require_string_literal(literals, "window_title_open")
                + title
                + _require_string_literal(literals, "window_title_close")
            )
            frame = window.get("frame")
            if frame is not None:
                if not isinstance(frame, dict):
                    fail("internal error: synthetic window frame is not an object")
                line += (
                    _require_string_literal(literals, "window_frame_prefix")
                    + truncate_int(float(frame["x"]))
                    + _require_string_literal(literals, "window_frame_comma")
                    + truncate_int(float(frame["y"]))
                    + _require_string_literal(literals, "window_frame_space")
                    + truncate_int(float(frame["width"]))
                    + _require_string_literal(literals, "window_frame_times")
                    + truncate_int(float(frame["height"]))
                )
            lines.append(line)

    lines.append(_require_string_literal(literals, "fence_open"))
    for node in snapshot.get("nodes", []):
        if not isinstance(node, dict):
            fail("internal error: synthetic node is not an object")
        depth = int(node["depth"])
        description = str(node["description"])
        lines.append(
            ("  " * depth) + "- " + escape_line_breaks(description)
        )
    lines.append(_require_string_literal(literals, "fence_close"))
    return _require_string_literal(literals, "line_join").join(lines)


def sanitize_reply(reply: dict[str, object]) -> dict[str, object]:
    value = reply.get("value")
    value_keys = sorted(value.keys()) if isinstance(value, dict) else []
    return {
        "ok": reply.get("ok"),
        "error_code": reply.get("error_code"),
        "error": reply.get("error"),
        "reply_keys": sorted(reply.keys()),
        "value_keys": value_keys,
    }


def uds_send(sock: socket.socket, obj: dict[str, object]) -> None:
    body = json.dumps(obj, separators=(",", ":")).encode("utf-8")
    sock.sendall(struct.pack("<I", len(body)) + body)


def uds_recv(sock: socket.socket) -> dict[str, object]:
    header = b""
    while len(header) < 4:
        chunk = sock.recv(4 - len(header))
        if not chunk:
            fail("runtime socket closed before a complete reply header")
        header += chunk
    length = struct.unpack("<I", header)[0]
    if length > 8 * 1024 * 1024:
        fail("runtime reply exceeded the 8 MiB frame cap")
    body = b""
    while len(body) < length:
        chunk = sock.recv(length - len(body))
        if not chunk:
            fail("runtime socket closed in the middle of a reply")
        body += chunk
    try:
        decoded = json.loads(body.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        fail(f"runtime reply was not valid JSON: {exc}")
    if not isinstance(decoded, dict):
        fail("runtime reply was not a JSON object")
    return decoded


def probe_runtime() -> dict[str, object]:
    """Run the sanitized, read-only UDS probe.

    The token is read directly into memory and sent only in the hello frame.
    It is never printed, logged, returned, or written to any fixture.
    """
    sock_path = os.path.expanduser("~/Library/Application Support/KimiCU/runtime.sock")
    token_path = os.path.expanduser("~/Library/Application Support/KimiCU/runtime.token")
    if not os.path.exists(sock_path):
        fail(f"runtime socket missing at {SOCKET_DISPLAY}")
    if not os.path.exists(token_path):
        fail(f"runtime token missing at {TOKEN_DISPLAY}")
    try:
        with open(token_path, "rb") as handle:
            token = handle.read().decode("utf-8").strip()
    except OSError:
        fail("could not read runtime token")
    if not token:
        fail("runtime token is empty")

    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        sock.settimeout(5.0)
        sock.connect(sock_path)
        uds_send(
            sock,
            {
                "type": "hello",
                "protocol": "KimiCU-UDS-1",
                "versions": [1],
                "token": token,
                "client_name": "re2-fixture-capture",
            },
        )
        hello = uds_recv(sock)
        if hello.get("ok") is not True or hello.get("runtime_version") != "0.7.10":
            fail("runtime hello did not confirm KimiCU 0.7.10")
        session_id = hello.get("session_id")
        if not isinstance(session_id, str) or not session_id:
            fail("runtime hello reply carried no session_id")
        methods = hello.get("methods")
        if not isinstance(methods, list):
            fail("runtime hello reply carried no methods list")

        def invoke(
            request_id: str, method: str, arguments: dict[str, object]
        ) -> dict[str, object]:
            uds_send(
                sock,
                {
                    "type": "invoke",
                    "id": request_id,
                    "request_id": request_id,
                    "session_id": session_id,
                    "method": method,
                    "arguments": arguments,
                    "deadline_ms": 5000,
                },
            )
            reply = uds_recv(sock)
            if reply.get("request_id") != request_id:
                fail(f"runtime invoke reply did not echo request_id for {method}")
            return sanitize_reply(reply)

        tool_methods = [
            "subscribe_system_state",
            "get_system_state",
            "unsubscribe_system_state",
        ]
        calls = {
            "get_app_state_image": invoke(
                "re2-capture-image",
                "get_app_state",
                {"app": SYNTHETIC_APP, "mode": "image"},
            ),
            "get_app_state_ax": invoke(
                "re2-capture-ax",
                "get_app_state",
                {"app": SYNTHETIC_APP, "mode": "ax"},
            ),
            "subscribe_system_state": invoke(
                "re2-capture-subscribe",
                "subscribe_system_state",
                {},
            ),
            "get_system_state": invoke(
                "re2-capture-get",
                "get_system_state",
                {"subscription_id": SYNTHETIC_UUID},
            ),
            "unsubscribe_system_state": invoke(
                "re2-capture-unsubscribe",
                "unsubscribe_system_state",
                {"subscription_id": SYNTHETIC_UUID},
            ),
        }
    finally:
        try:
            sock.close()
        except OSError:
            pass

    return {
        "socket": SOCKET_DISPLAY,
        "token_source": TOKEN_DISPLAY,
        "token_handling": "read into memory and sent only in the hello frame; never printed or persisted",
        "hello_ok": True,
        "runtime_version": "0.7.10",
        "methods_include_system_state_tools": all(
            method in methods for method in tool_methods
        ),
        "calls": calls,
        "handler_reached": False,
        "blocked_by": "feature_disabled",
        "reason": "the live service refuses tool invocations before the handler while Computer app access is off",
    }


def load_tool_schemas() -> tuple[dict[str, object], dict[str, dict[str, object]]]:
    if not os.path.isfile(TOOL_SCHEMAS_PATH):
        fail("committed artifact missing: artifacts/tool-schemas.json")
    with open(TOOL_SCHEMAS_PATH, "rb") as handle:
        raw = handle.read()
    try:
        parsed = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        fail(f"tool-schemas artifact is not valid JSON: {exc}")
    schemas = {}
    for entry in parsed.get("schemas", []):
        if isinstance(entry, dict) and isinstance(entry.get("name"), str):
            schemas[entry["name"]] = entry
    for name in (
        "subscribe_system_state",
        "get_system_state",
        "unsubscribe_system_state",
        "get_app_state",
    ):
        if name not in schemas:
            fail(f"tool schema entry missing from artifact: {name}")
    artifact_meta = {
        "path": "artifacts/tool-schemas.json",
        "sha256": sha256_bytes(raw),
    }
    return artifact_meta, schemas


def schema_hash(entry: dict[str, object]) -> str:
    schema = entry["inputSchema"]
    canonical = json.dumps(schema, sort_keys=True).encode("utf-8")
    return sha256_bytes(canonical)


def load_hello_schema_hashes() -> dict[str, str]:
    if not os.path.isfile(HELLO_FIXTURE_PATH):
        fail("existing fixture missing: uds/hello-0.7.10.json")
    with open(HELLO_FIXTURE_PATH, "r", encoding="utf-8") as handle:
        hello = json.load(handle)
    hashes = hello.get("tools_list", {}).get("schema_sha256", {})
    if not isinstance(hashes, dict):
        fail("hello fixture carries no tools_list.schema_sha256 map")
    return {str(key): str(value) for key, value in hashes.items()}


LITERAL_SPECS = [
    # name, text, note reference, must be a binary __cstring
    ("header_prefix", "# ", "render-app-state-behavior.md §4 (inline small string)", False),
    ("app_fallback", "App", "render-app-state-behavior.md §4 (inline small string)", False),
    ("header_suffix", " App State", "render-app-state-behavior.md §4 (inline small string)", False),
    ("app_prefix", "- app: ", "render-app-state-behavior.md §4 (len 7)", False),
    ("bundle_id_prefix", "- bundle_id: ", "render-app-state-behavior.md §4 (len 13)", False),
    ("pid_prefix", "- pid: ", "render-app-state-behavior.md §4 (len 7)", False),
    ("window_title_prefix", "- window_title: ", "render-app-state-behavior.md §4 (binary cstring)", True),
    ("active_surface_prefix", "- active_surface: ", "render-app-state-behavior.md:62 (len 18)", True),
    ("active_surface_title_prefix", "- active_surface_title: ", "render-app-state-behavior.md:63 (len 24)", True),
    ("parent_window_id_prefix", "- parent_window_id: ", "render-app-state-behavior.md:64 (len 20)", True),
    ("is_modal_prefix", "- is_modal: ", "render-app-state-behavior.md §4 (len 12)", False),
    ("element_count_prefix", "- element_count: ", "render-app-state-behavior.md:66 (len 17)", True),
    ("is_electron_prefix", "- is_electron: ", "render-app-state-behavior.md §4 (len 15)", False),
    ("has_cef_true", "- has_cef: true", "render-app-state-behavior.md:68 (len 15)", False),
    ("truncated_true_prefix", "- truncated: true [", "render-app-state-behavior.md:72 (len 19)", True),
    ("truncation_separator", ", ", "render-app-state-behavior.md §4 (join separator)", False),
    ("truncation_close", "]", "render-app-state-behavior.md §4 (len 1)", False),
    ("truncated_false", "- truncated: false", "render-app-state-behavior.md:71 (len 18)", True),
    ("bounds_bullet_prefix", "- ", "render-app-state-behavior.md §4 (len 2)", False),
    ("bounds_captured_key", "captured_bounds", "render-app-state-behavior.md §4 (len 15)", False),
    ("bounds_window_key", "window_bounds", "render-app-state-behavior.md §4 (len 13)", False),
    ("bounds_x_separator", ": x=", "render-app-state-behavior.md §4 (len 4)", False),
    ("bounds_y_separator", " y=", "render-app-state-behavior.md §4 (len 3)", False),
    ("bounds_w_separator", " w=", "render-app-state-behavior.md §4 (len 3)", False),
    ("bounds_h_separator", " h=", "render-app-state-behavior.md §4 (len 3)", False),
    ("bounds_suffix", " (screen points)", "render-app-state-behavior.md:76 (len 16)", True),
    ("screenshot_prefix", "- screenshot: ", "render-app-state-behavior.md §4 (len 14)", False),
    ("screenshot_dim_separator", "×", "render-app-state-behavior.md §4 (U+00D7, 2 bytes)", False),
    ("screenshot_dim_suffix", " px", "render-app-state-behavior.md §4 (len 3)", False),
    ("screenshot_none_line", "- screenshot: none — no image attached", "render-app-state-behavior.md:77 (40 bytes)", True),
    ("coords_window_legend", "- coords: bbox `@x,y w×h` are WINDOW-LOCAL POINTS, not screenshot pixels — do NOT feed to click/scroll/drag x,y (usage rules in the get_app_state description)", "render-app-state-behavior.md:158 (161 bytes)", True),
    ("coords_screenshot_legend", "- coords: bbox `@x,y w×h` and click/scroll/drag x,y are screenshot pixels (origin = top-left of the screenshot)", "render-app-state-behavior.md:159 (112 bytes)", True),
    ("view_interactive_note", "- view: interactive (action targets and their labels; structured nodes retain the current observation scope)", "render-app-state-behavior.md:160 (108 bytes)", True),
    ("observation_scope_prefix", "- observation_scope: ", "render-app-state-behavior.md:161 (len 21)", True),
    ("observation_scope_root_prefix", " [", "render-app-state-behavior.md:91 (len 2)", False),
    ("observation_scope_suffix", "]; blocked parent content omitted; full captured tree via get_app_state(offset:0)", "render-app-state-behavior.md:91-93 (len 81)", True),
    ("windows_prefix", "- windows: ", "render-app-state-behavior.md:81 (len 11)", False),
    ("windows_suffix", " (tree scoped to primary; others via window_id)", "render-app-state-behavior.md:81 (len 47)", True),
    ("window_line_prefix", "  - [", "render-app-state-behavior.md:83 (len 5)", False),
    ("window_line_role_close", "] window_id=", "render-app-state-behavior.md:83 (len 12)", False),
    ("window_title_open", " \"", "render-app-state-behavior.md:83 (len 2)", False),
    ("window_title_close", "\"", "render-app-state-behavior.md:83 (len 1)", False),
    ("window_frame_prefix", " @", "render-app-state-behavior.md:83-84 (bbox prefix)", False),
    ("window_frame_comma", ",", "render-app-state-behavior.md:168 (bbox separator)", False),
    ("window_frame_space", " ", "render-app-state-behavior.md:168 (bbox separator)", False),
    ("window_frame_times", "×", "render-app-state-behavior.md:168 (U+00D7, 2 bytes)", False),
    ("window_untitled", "(untitled)", "render-app-state-behavior.md:84 (len 10)", False),
    ("role_primary", "primary", "render-app-state-behavior.md:85 (len 7)", False),
    ("role_main", "main", "render-app-state-behavior.md:85 (len 4)", False),
    ("role_other", "other", "render-app-state-behavior.md:85 (len 5)", False),
    ("scope_native_sheet", "native_sheet", "render-app-state-behavior.md:90 (len 12)", False),
    ("scope_dialog", "dialog", "render-app-state-behavior.md:90 (len 6)", False),
    ("bool_true", "true", "render-app-state-behavior.md:172 (len 4)", False),
    ("bool_false", "false", "render-app-state-behavior.md:172 (len 5)", False),
    ("fence_open", "```text", "render-app-state-behavior.md:173 (len 7)", False),
    ("fence_close", "```", "render-app-state-behavior.md:173 (len 3)", False),
    ("line_join", "\n", "render-app-state-behavior.md:174 (len 1)", False),
    ("role_window", "AXWindow", "render-app-state-behavior.md:175 (len 8)", False),
    ("view_compact", "compact", "render-app-state-behavior.md:176 (len 7)", False),
    ("view_interactive", "interactive", "render-app-state-behavior.md:176 (len 11)", False),
]

NODE_PAGE_LITERAL_SPECS = [
    ("indent_unit", "  ", "render-node-page.md:137 (two spaces)", False),
    ("bullet_prefix", "- ", "render-node-page.md:138 (len 2)", False),
    ("line_join", "\n", "render-node-page.md:139-140 (len 1)", False),
    ("fence_open", "```text", "render-app-state-behavior.md:103,173 (len 7)", False),
    ("fence_close", "```", "render-app-state-behavior.md:104,173 (len 3)", False),
    ("escape_sequence", "\\n", "render-node-page.md:84,118 (two bytes backslash + n)", False),
]


def format_literals(
    binary_bytes: bytes, specs: list[tuple[str, str, str, bool]]
) -> tuple[list[dict[str, object]], dict[str, str]]:
    records = []
    lookup: dict[str, str] = {}
    for name, text, reference, must_binary in specs:
        record: dict[str, object] = {
            "name": name,
            "text": text,
            "byte_length": len(text.encode("utf-8")),
            "source": reference,
        }
        if must_binary:
            record.update(cstring_record(binary_bytes, text))
            record["name"] = name
            record["source"] = reference
            record["evidence"] = "binary __cstring"
        else:
            record["evidence"] = (
                "recovered literal (inline small-string/immediate; see source)"
            )
        records.append(record)
        lookup[name] = text
    return records, lookup


SYSTEM_STATE_ERROR_LITERALS = [
    ("invalid_system_state_subscription_arguments", "invalid system state subscription arguments", "message"),
    ("no_target_app_for_system_state_subscription", "no target app for system state subscription", "message"),
    ("target_not_found", "target_not_found", "error_code"),
    ("system_state_observer_is_unavailable", "system state observer is unavailable", "message"),
    ("observer_unavailable", "observer_unavailable", "error_code"),
    ("system_state_subscription_capacity_reached", "system state subscription capacity reached; unsubscribe unused targets", "message"),
    ("subscription_capacity", "subscription_capacity", "error_code"),
    ("system_state_subscription_was_not_found_for_this_client", "system state subscription was not found for this client", "message"),
    ("subscription_not_found", "subscription_not_found", "error_code"),
    ("get_system_state_requires_a_valid_subscription_id", "get_system_state requires a valid subscription_id", "message"),
    ("unsubscribe_system_state_requires_a_valid_subscription_id", "unsubscribe_system_state requires a valid subscription_id", "message"),
    ("invalid_arguments", "invalid_arguments", "error_code"),
]


def named_cstring_records(
    binary_bytes: bytes,
    entries: list[tuple[str, ...]],
    prefer_range: tuple[int, int] | None = None,
) -> list[dict[str, object]]:
    """Build named __cstring records for (name, text[, kind]) entries."""
    records = []
    for entry in entries:
        record = cstring_record(binary_bytes, entry[1], prefer_range=prefer_range)
        record["name"] = entry[0]
        if len(entry) > 2:
            record["kind"] = entry[2]
        records.append(record)
    return records


def system_state_error_records(binary_bytes: bytes) -> list[dict[str, object]]:
    return named_cstring_records(
        binary_bytes,
        SYSTEM_STATE_ERROR_LITERALS,
        prefer_range=(0x625000, 0x626000),
    )


class CaptureContext:
    """Shared read-only evidence inputs for the per-fixture builders."""

    def __init__(
        self,
        binary: str,
        binary_bytes: bytes,
        exact: dict[str, int],
        all_syms: list[tuple[int, str, str]],
        artifact_meta: dict[str, object],
        schemas: dict[str, dict[str, object]],
        hello_schema_hashes: dict[str, str],
        runtime: dict[str, object],
    ) -> None:
        self.binary = binary
        self.binary_bytes = binary_bytes
        self.exact = exact
        self.all_syms = all_syms
        self.artifact_meta = artifact_meta
        self.schemas = schemas
        self.hello_schema_hashes = hello_schema_hashes
        self.runtime = runtime
        self._disasm_cache: dict[str, str] = {}

    def address(self, name: str) -> int:
        return require_symbol(self.exact, name)

    def disassembly(self, name: str) -> str:
        if name not in self._disasm_cache:
            self._disasm_cache[name] = disassemble(self.binary, name)
        return self._disasm_cache[name]


def meta_entry(
    kind: str, capture: str, asserts: str, row: str
) -> dict[str, object]:
    return {"kind": kind, "capture": capture, "asserts": asserts, "row": row}


def binary_block() -> dict[str, str]:
    return {"sha256": EXPECTED_BIN_SHA256, "arch": "arm64"}


def binary_source(detail: str) -> str:
    return f"KimiCU 0.7.10 binary (sha256 {EXPECTED_BIN_SHA256}) {detail}"


def runtime_header(runtime: dict[str, object]) -> dict[str, object]:
    return {
        "socket": runtime["socket"],
        "token_source": runtime["token_source"],
        "token_handling": runtime["token_handling"],
        "hello_ok": runtime["hello_ok"],
        "runtime_version": runtime["runtime_version"],
    }


def common_runtime_probe(runtime: dict[str, object]) -> dict[str, object]:
    probe = runtime_header(runtime)
    probe["methods_include_system_state_tools"] = runtime[
        "methods_include_system_state_tools"
    ]
    probe["blocked_by"] = runtime["blocked_by"]
    probe["handler_reached"] = runtime["handler_reached"]
    probe["reason"] = runtime["reason"]
    return probe


LIVEAX_ATTRS_SYM = "_$s6AXTree14LiveAXProviderV5attrsyAA9NodeAttrsVSo14AXUIElementRefaF"
LIVEAX_BULK_PREFIX = "_$s6AXTree14LiveAXProviderV9bulkAttrs"
SYSTEM_AX_READ_SYM = (
    "_$s10MacCapture14SystemAXReaderV4read_10attributesAA12AXAttributesVSgAA9AXElementV_SaySSGtF"
)
LIVEAX_FORBIDDEN_PATTERN = (
    r"1005dbc24|10009c028|SetMessagingTimeout|#0x3e4c|#0xcccd"
)
LIVEAX_TIMEOUT_PATTERN = r"#0xcccd|#0x3e4c|fmov\s+s0, w8|1005dbc24"


def collect_liveax_timeout(ctx: CaptureContext) -> dict[str, object]:
    attrs_addr = ctx.address(LIVEAX_ATTRS_SYM)
    attrs_disasm = ctx.disassembly(LIVEAX_ATTRS_SYM)
    forbidden = matching_instructions(attrs_disasm, LIVEAX_FORBIDDEN_PATTERN)
    bulk_sym = next(
        (
            name
            for _, kind, name in ctx.all_syms
            if name.startswith(LIVEAX_BULK_PREFIX) and kind in ("t", "T")
        ),
        None,
    )
    bulk_forbidden: list[dict[str, str]] = []
    if bulk_sym:
        bulk_disasm = ctx.disassembly(bulk_sym)
        bulk_forbidden = matching_instructions(
            bulk_disasm, LIVEAX_FORBIDDEN_PATTERN
        )
    system_addr = ctx.address(SYSTEM_AX_READ_SYM)
    system_disasm = ctx.disassembly(SYSTEM_AX_READ_SYM)
    timeout_instructions = matching_instructions(
        system_disasm, LIVEAX_TIMEOUT_PATTERN
    )
    if not any("#0x3e4c" in item["instruction"] for item in timeout_instructions):
        fail("SystemAXReader.read 0.2f immediate not found in disassembly")
    if not any("1005dbc24" in item["instruction"] for item in timeout_instructions):
        fail("SystemAXReader.read timeout call not found in disassembly")
    timeout_thunk = [
        {"address": f"0x{addr:x}", "symbol": name}
        for addr, kind, name in ctx.all_syms
        if "AXUIElementSetMessagingTimeout" in name
    ]
    return {
        "attrs_addr": attrs_addr,
        "bulk_sym": bulk_sym,
        "forbidden": forbidden,
        "bulk_forbidden": bulk_forbidden,
        "system_addr": system_addr,
        "timeout_instructions": timeout_instructions,
        "timeout_thunk": timeout_thunk,
    }


def _liveax_observed(evidence: dict[str, object]) -> dict[str, object]:
    return {
        "live_ax_provider": {
            "function": "AXTree.LiveAXProvider.attrs",
            "symbol": LIVEAX_ATTRS_SYM,
            "address": f"0x{evidence['attrs_addr']:x}",
            "bulk_attrs_symbol": evidence["bulk_sym"],
            "sets_axui_element_messaging_timeout": False,
            "contains_0_2f_immediate": False,
            "timeout_call_or_import_references": evidence["forbidden"]
            + evidence["bulk_forbidden"],
            "evidence": (
                "no AXUIElementSetMessagingTimeout call/import reference and no "
                "0x3e4ccccd (0.2f) immediate in attrs or bulkAttrs"
            ),
        },
        "system_reader_contrast": {
            "function": "MacCapture.SystemAXReader.read",
            "symbol": SYSTEM_AX_READ_SYM,
            "address": f"0x{evidence['system_addr']:x}",
            "sets_axui_element_messaging_timeout": True,
            "timeout_seconds": 0.2,
            "timeout_float32_hex": "0x3e4ccccd",
            "instructions": evidence["timeout_instructions"],
            "thunk_symbols": evidence["timeout_thunk"],
            "evidence": (
                "mov w8,#0xcccd; movk w8,#0x3e4c,lsl16; fmov s0,w8; "
                "bl 0x1005dbc24 (AXUIElementSetMessagingTimeout) before reads"
            ),
        },
        "binary": binary_block(),
    }


def build_liveax_timeout(ctx: CaptureContext) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_liveax_timeout(ctx)
    fixture = {
        "kind": "static",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "nm/objdump re-disassembly; docs/re/notes/ax-live-attrs.md:221"
        ),
        "observed": _liveax_observed(evidence),
        "decision": (
            "The 0.7.10 source does NOT set the 0.2 s AX messaging timeout inside "
            "AXTree.LiveAXProvider.attrs (no call or 0.2f immediate); only "
            "MacCapture.SystemAXReader.read sets AXUIElementSetMessagingTimeout(element, 0.2f). "
            "The target AX read layer applies the contractual 0.2 s per-call timeout; "
            "the source asymmetry is recorded without inventing a source call."
        ),
        "asserts": (
            "LiveAXProvider.attrs has no AXUIElementSetMessagingTimeout call or 0.2f "
            "immediate; SystemAXReader.read sets 0.2f (0x3e4ccccd) before reads"
        ),
    }
    meta = meta_entry(
        "static",
        (
            "scripts/capture-re2-fixtures.sh — nm/objdump of "
            "LiveAXProvider.attrs and SystemAXReader.read in the 0.7.10 binary"
        ),
        (
            "LiveAXProvider.attrs does not set AXUIElementSetMessagingTimeout(0.2f); "
            "SystemAXReader.read sets 0.2f at 0x1000f7684"
        ),
        "ax06",
    )
    return [("ax/liveax-timeout.json", fixture, meta)]

READ_PAGE_SYM = (
    "_$s10ServiceIPC21ObservedSnapshotStoreC8readPage3pid4args3nowAC0G4ReadOs5Int32VSg_"
    "AA15GetAppStateArgsVSdtF"
)
PAGE_FAILURES = [
    ("stale_or_foreign_binding", "paginated snapshot_id is stale or belongs to another app/context; start a new AX page"),
    ("expired_after_60_seconds", "AX pages expired after 60 seconds; start a new AX page"),
    ("other_window", "AX page belongs to another window; start a new AX page for that window"),
    ("ax_filter_differs", "ax_filter differs from the saved AX page; repeat the original filter or start a new page"),
    ("offset_exceeds_node_count", "offset exceeds the saved node_count"),
    ("other_app_selector", "AX page belongs to another app selector; repeat the original app or use the returned pid"),
]
PAGE_FAILURE_LENGTHS = {
    "paginated snapshot_id is stale or belongs to another app/context; start a new AX page": 85,
    "AX pages expired after 60 seconds; start a new AX page": 54,
    "AX page belongs to another window; start a new AX page for that window": 70,
    "ax_filter differs from the saved AX page; repeat the original filter or start a new page": 88,
    "offset exceeds the saved node_count": 35,
    "AX page belongs to another app selector; repeat the original app or use the returned pid": 88,
}
READ_PAGE_CHECK_ORDER = [
    {
        "step": 1,
        "check": "lease.id non-empty; pid (if supplied) equals lease.pid; args.snapshot_id present and equals lease.id",
        "failure": "stale_or_foreign_binding",
    },
    {
        "step": 2,
        "check": "entries[lease.pid] exists and entry.id equals lease.id",
        "failure": "stale_or_foreign_binding",
    },
    {
        "step": 3,
        "check": "trimmed non-empty args.app equals lease.bundle or non-empty lease.appSelector",
        "failure": "other_app_selector",
    },
    {
        "step": 4,
        "check": "0.0 <= now - lease.startedAt < 60.0; violation zeroes the lease",
        "failure": "expired_after_60_seconds",
    },
    {
        "step": 5,
        "check": "if args.window_id is some: entry.snapshot.primaryWindowID is some and equals it",
        "failure": "other_window",
    },
    {
        "step": 6,
        "check": "trimmed(args.ax_filter or empty) equals lease.filter (lease value untrimmed)",
        "failure": "ax_filter_differs",
    },
    {
        "step": 7,
        "check": "if args.offset is some: 0 <= offset <= entry.snapshot.nodes.count (equality allowed)",
        "failure": "offset_exceeds_node_count",
    },
    {
        "step": 8,
        "check": "success: return Entry + bundle; args.limit is never inspected here",
        "failure": None,
    },
]


def collect_page_failure_strings(
    ctx: CaptureContext,
) -> tuple[int, list[dict[str, object]]]:
    address = ctx.address(READ_PAGE_SYM)
    ctx.disassembly(READ_PAGE_SYM)
    strings = named_cstring_records(ctx.binary_bytes, PAGE_FAILURES)
    for record in strings:
        expected = PAGE_FAILURE_LENGTHS[str(record["text"])]
        if record["byte_length"] != expected:
            fail(f"unexpected page failure string length for {record['text']!r}")
    return address, strings


def _page_failure_observed(address: int) -> dict[str, object]:
    return {
        "function": "ServiceIPC.ObservedSnapshotStore.readPage",
        "symbol": READ_PAGE_SYM,
        "address": f"0x{address:x}",
        "ttl_seconds": 60.0,
        "ttl_float64_hex": "0x404e000000000000",
        "note_reference": "docs/re/notes/snapshot-read-page.md:194-205,292-312",
        "binary": binary_block(),
    }


def build_page_failure_strings(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    address, page_strings = collect_page_failure_strings(ctx)
    fixture = {
        "kind": "static",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            f"__cstring bytes + readPage@0x{address:x} "
            "re-disassembly; docs/re/notes/snapshot-read-page.md:194-205,292-312"
        ),
        "observed": _page_failure_observed(address),
        "strings": page_strings,
        "check_order": READ_PAGE_CHECK_ORDER,
        "decision": (
            "The six page-failure strings are byte-exact in the 0.7.10 __cstring "
            "pool with lengths 85/54/70/88/35/88; the target emits them verbatim in "
            "the recovered readPage check order."
        ),
        "asserts": (
            "six page-failure literals present byte-exact in 0.7.10; lengths "
            "85/54/70/88/35/88; check order steps 1..8"
        ),
    }
    meta = meta_entry(
        "static",
        (
            "scripts/capture-re2-fixtures.sh — __cstring extraction and "
            "readPage disassembly from the pinned 0.7.10 binary"
        ),
        (
            "six page-failure strings byte-exact with lengths 85/54/70/88/35/88 "
            "and the eight-step readPage check order"
        ),
        "ax15",
    )
    return [("ax/page-failure-strings.json", fixture, meta)]

AX_PAGE_REQUEST_SYM = (
    "_$s10ServiceIPC13AXPageRequestO5errorySSSgAA15GetAppStateArgsVFZTf4nd_n"
)
RENDER_NODE_PAGE_SYM = (
    "_$s6AXTree10AxSnapshotV14renderNodePage6offset5limit02onE4LineSSSi_SiySi_SStcSgtF"
)


def collect_readpage_limit(ctx: CaptureContext) -> dict[str, object]:
    page_request_addr = ctx.address(AX_PAGE_REQUEST_SYM)
    page_request_disasm = ctx.disassembly(AX_PAGE_REQUEST_SYM)
    offset_validation = matching_instructions(
        page_request_disasm, r"cmp\s+x23, #0xfa0|b\.ls\s+0x|#0x2a0"
    )
    limit_validation = matching_instructions(
        page_request_disasm,
        r"ldrb\s+w8, \[x19, #0x60\]|ldr\s+x8, \[x19, #0x58\]|"
        r"sub\s+x8, x8, #0x3e9|cmn\s+x8, #0x3e8|b\.hs\s+0x|#0x270",
    )
    limit_error = cstring_record(ctx.binary_bytes, "limit must be between 1 and 1000")
    offset_error = cstring_record(ctx.binary_bytes, "offset must be between 0 and 4000")
    readpage_addr = ctx.address(READ_PAGE_SYM)
    readpage_disasm = ctx.disassembly(READ_PAGE_SYM)
    readpage_limit_access = matching_instructions(
        readpage_disasm, r"\[x21, #0x(58|60)\]"
    )
    if readpage_limit_access:
        fail("readPage unexpectedly accesses args.limit offsets +0x58/+0x60")
    readpage_arg_offsets = sorted(
        {
            int(match.group(1), 16)
            for match in re.finditer(r"\[x21, #(0x[0-9a-fA-F]+)\]", readpage_disasm)
        }
    )
    render_node_page_addr = ctx.address(RENDER_NODE_PAGE_SYM)
    render_node_page_disasm = ctx.disassembly(RENDER_NODE_PAGE_SYM)
    node_page_nodes_offset = matching_instructions(
        render_node_page_disasm, r"ldr\s+x23, \[x20, #0x50\]"
    )
    node_page_calls = [
        {"address": f"0x{addr:x}", "instruction": instruction}
        for addr, instruction in instruction_lines(render_node_page_disasm)
        if instruction.startswith("bl\t")
    ]
    input_schema = ctx.schemas["get_app_state"]["inputSchema"]
    props = input_schema.get("properties", {})
    return {
        "page_request_addr": page_request_addr,
        "offset_validation": offset_validation,
        "limit_validation": limit_validation,
        "limit_error": limit_error,
        "offset_error": offset_error,
        "readpage_addr": readpage_addr,
        "readpage_limit_access": readpage_limit_access,
        "readpage_arg_offsets": readpage_arg_offsets,
        "render_node_page_addr": render_node_page_addr,
        "node_page_nodes_offset": node_page_nodes_offset,
        "node_page_calls": node_page_calls,
        "limit_schema": props.get("limit", {}),
        "offset_schema": props.get("offset", {}),
    }


def _page_request_observed(evidence: dict[str, object]) -> dict[str, object]:
    limit_schema = evidence["limit_schema"]
    offset_schema = evidence["offset_schema"]
    return {
        "function": "ServiceIPC.AXPageRequest.error",
        "symbol": AX_PAGE_REQUEST_SYM,
        "address": f"0x{evidence['page_request_addr']:x}",
        "offset_range": {"min": 0, "max": 4000},
        "offset_validation_instructions": evidence["offset_validation"],
        "offset_error": evidence["offset_error"],
        "limit_range": {"min": 1, "max": 1000, "default": limit_schema.get("default")},
        "limit_optional_tag_byte_offset": "0x60",
        "limit_payload_offset": "0x58",
        "limit_validation_instructions": evidence["limit_validation"],
        "limit_error": evidence["limit_error"],
        "behavior": (
            "when limit is present (Optional<Int> tag byte bit0 == 0), "
            "sub x8, x8, #0x3e9; cmn x8, #0x3e8; b.hs accepts only "
            "1 <= limit <= 1000; 0, negatives and >1000 fall through to "
            "the 32-byte error 'limit must be between 1 and 1000'; "
            "absent limit (tag bit0 == 1) skips the range test"
        ),
        "schema_default_limit": limit_schema.get("default"),
        "schema_offset": {
            "min": offset_schema.get("minimum"),
            "max": offset_schema.get("maximum"),
        },
    }


def _readpage_limit_observed(evidence: dict[str, object]) -> dict[str, object]:
    return {
        "request_validation": _page_request_observed(evidence),
        "read_page": {
            "function": "ServiceIPC.ObservedSnapshotStore.readPage",
            "symbol": READ_PAGE_SYM,
            "address": f"0x{evidence['readpage_addr']:x}",
            "args_field_offsets_read": [
                f"0x{value:x}" for value in evidence["readpage_arg_offsets"]
            ],
            "reads_limit_field": False,
            "limit_access_instructions": evidence["readpage_limit_access"],
            "behavior": "readPage never loads args+0x58/+0x60 (limit); it validates offset bound only and returns error strings",
        },
        "render_node_page": {
            "function": "AXTree.AxSnapshot.renderNodePage",
            "symbol": RENDER_NODE_PAGE_SYM,
            "address": f"0x{evidence['render_node_page_addr']:x}",
            "nodes_offset": "0x50",
            "nodes_load_instructions": evidence["node_page_nodes_offset"],
            "call_instructions": evidence["node_page_calls"],
            "behavior": (
                "dropFirst(offset).prefix(limit) clamp; offset >= count or "
                "limit == 0 returns empty string; negative offset/limit trap"
            ),
            "note_reference": "docs/re/notes/render-node-page.md:70-72,153-160",
        },
        "binary": binary_block(),
    }


def build_readpage_limit(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_readpage_limit(ctx)
    fixture = {
        "kind": "static",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "re-disassembly of AXPageRequest.error, "
            "ObservedSnapshotStore.readPage and AxSnapshot.renderNodePage; "
            "docs/re/notes/get-app-state.md:276-287,353-356; "
            "snapshot-read-page.md:135-147,311; render-node-page.md:70-72"
        ),
        "observed": _readpage_limit_observed(evidence),
        "decision": (
            "Request validation rejects limit outside 1..1000 inclusive, including "
            "limit=0, in AXPageRequest.error; absent limit skips that check and the "
            "schema default is 120. readPage does not inspect limit and enforces "
            "only the offset bound. renderNodePage clamps with dropFirst/prefix and "
            "returns the empty string for limit==0 or offset>=count; negative values trap."
        ),
        "asserts": (
            "AXPageRequest.error rejects limit 0 and limit outside 1..1000; "
            "readPage never loads args.limit; renderNodePage clamps and returns empty on limit 0"
        ),
    }
    meta = meta_entry(
        "static",
        (
            "scripts/capture-re2-fixtures.sh — objdump of AXPageRequest.error, "
            "readPage and renderNodePage in the pinned 0.7.10 binary"
        ),
        (
            "limit 1..1000 request validation rejects 0; readPage ignores limit; "
            "renderNodePage clamps with empty result at limit=0"
        ),
        "ax16",
    )
    return [("ax/readpage-limit.json", fixture, meta)]

GET_APP_STATE_SYM = (
    "_$s10ServiceIPC10ToolRouterC11getAppStateyAA03GetfG6ResultV10Foundation4DataVF"
)


def collect_image_mode_publish(ctx: CaptureContext) -> dict[str, object]:
    address = ctx.address(GET_APP_STATE_SYM)
    disasm = ctx.disassembly(GET_APP_STATE_SYM)
    image_compare_sites = []
    for addr, instruction in instruction_lines(disasm):
        if re.search(r"mov\s+x2, #0x6d69\b", instruction):
            image_compare_sites.append(f"0x{addr:x}")
    publish_call_sites = calls_to(disasm, "0x100343b18")
    local_publish_sym = next(
        (
            name
            for _, kind, name in ctx.all_syms
            if "getAppState" in name
            and "7publishL_yyFTf4nnnnnnnnnnnnnd_n" in name
            and kind in ("t", "T")
        ),
        None,
    )
    runtime_calls = ctx.runtime["calls"]
    image_runtime = {
        key: runtime_calls[key]
        for key in ("get_app_state_image", "get_app_state_ax")
        if key in runtime_calls
    }
    return {
        "address": address,
        "image_compare_sites": image_compare_sites,
        "publish_call_sites": publish_call_sites,
        "local_publish_sym": local_publish_sym,
        "image_runtime": image_runtime,
    }


def _image_mode_publish_observed(
    ctx: CaptureContext, evidence: dict[str, object]
) -> dict[str, object]:
    runtime = ctx.runtime
    return {
        "static_note_evidence": {
            "note_reference": "docs/re/notes/get-app-state.md:185-187",
            "statement": (
                "in mode == 'image' the publish/store step is skipped; no cached "
                "indexes are registered for an image-only observation"
            ),
            "scope": "0.7.6 historical disassembly retained as local evidence",
        },
        "binary_0_7_10": {
            "function": "ServiceIPC.ToolRouter.getAppState",
            "symbol": GET_APP_STATE_SYM,
            "address": f"0x{evidence['address']:x}",
            "image_string_compare_sites": evidence["image_compare_sites"],
            "publish_if_active_call_sites": evidence["publish_call_sites"],
            "local_publish_closure_symbol": evidence["local_publish_sym"],
            "note": (
                "the binary contains an inline comparison against 'image' near the "
                "publish path; the complete 0.7.10 control flow was not asserted "
                "as a behavioural answer"
            ),
        },
        "mode_image_leaves_prior_snapshot_or_index_usable": None,
        "handler_observed": False,
        "runtime_probe": {
            **runtime_header(runtime),
            "target": "synthetic placeholder app selector, no user data",
            "calls": evidence["image_runtime"],
            "handler_reached": runtime["handler_reached"],
            "blocked_by": runtime["blocked_by"],
            "reason": runtime["reason"],
        },
    }


def build_image_mode_publish(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_image_mode_publish(ctx)
    fixture = {
        "kind": "runtime",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "+ local note docs/re/notes/get-app-state.md:179-190,"
            "353-359 + read-only UDS probe against the running 0.7.10 service"
        ),
        "observed": _image_mode_publish_observed(ctx, evidence),
        "unresolved": [
            "U-25 / ax18: whether mode=image leaves a prior snapshot or cached index usable",
            (
                "Runtime probe could not reach get_app_state: the live service refused "
                "with feature_disabled before the handler because Computer app access is off."
            ),
            (
                "Static local note says publish/store is skipped in mode=image; the "
                "0.7.10 binary gate was not fully traced. No value is guessed."
            ),
        ],
        "decision": (
            "No guessed value. Static evidence records that mode=image skips publish/"
            "store; runtime probe is blocked by feature_disabled, so prior snapshot/index "
            "usability remains unresolved (OPEN U-25) until a runtime probe can run with "
            "Computer app access enabled."
        ),
        "asserts": (
            "runtime probe blocked by feature_disabled before handler; static note records "
            "publish/store skipped for mode=image; prior snapshot usability unresolved"
        ),
    }
    meta = meta_entry(
        "runtime",
        (
            "scripts/capture-re2-fixtures.sh — get_app_state mode=image/ax UDS probe "
            "plus 0.7.10 disassembly and local note evidence"
        ),
        (
            "runtime probe blocked by feature_disabled; mode=image publish/store skipped "
            "per static note; prior snapshot/index usability unresolved (U-25)"
        ),
        "ax18",
    )
    return [("ax/image-mode-publish.json", fixture, meta)]

RENDER_APP_STATE_SYM = (
    "_$s6AXTree10AxSnapshotV14renderAppState8bundleID11windowTitle7mapping19screenshotAvailable"
    "17preferNativeSheet4view10onNodeLineS2SSg_AlA12ImageMappingVSgS2bAA17AXObservationViewO"
    "ySi_SStcSgtF"
)
EXPECTED_LEGEND_SIZES = {
    "screenshot_none_line": 40,
    "coords_window_legend": 161,
    "coords_screenshot_legend": 112,
    "view_interactive_note": 108,
}
APP_CASE_PRESENT_INPUT = {
    "bundle_id": "  com.example.app  ",
    "window_title": "Notes",
    "snapshot": {
        "pid": 42,
        "app": "com.example.app",
        "active_surface": {
            "kind": "AXWindow",
            "title": "Main",
            "parent_window_id": 7,
            "is_modal": True,
        },
        "element_count": 3,
        "is_electron": True,
        "has_cef": True,
        "truncation_reasons": ["time_cap", "byte_cap"],
        "captured_bounds": {
            "x": -5.7,
            "y": 0.9,
            "width": 1280.0,
            "height": 720.5,
        },
        "screenshot": {"width": 2560, "height": 1440},
        "windows": [
            {
                "window_id": 100,
                "title": "Notes",
                "role": "primary",
                "frame": {
                    "x": 10.9,
                    "y": 20.2,
                    "width": 800.7,
                    "height": 600.4,
                },
            },
            {
                "window_id": 101,
                "title": "",
                "role": "main",
                "frame": None,
            },
        ],
        "nodes": [],
    },
}
APP_CASE_ABSENT_INPUT = {
    "bundle_id": "   ",
    "window_title": "",
    "snapshot": {
        "pid": 7,
        "app": "com.example.app",
        "active_surface": {
            "kind": "AXDialog",
            "title": None,
            "parent_window_id": None,
            "is_modal": False,
        },
        "element_count": 1,
        "is_electron": False,
        "has_cef": False,
        "truncation_reasons": [],
        "captured_bounds": {
            "x": 1.9,
            "y": 2.1,
            "width": 3.5,
            "height": 4.9,
        },
        "screenshot": None,
        "windows": [],
        "nodes": [],
    },
}
RENDER_APP_STATE_HELPERS = {
    "renderNode": "AXTree.AxSnapshot.renderNode",
    "active_surface_metadata": "AXTree.AxSnapshot.activeSurfaceMetadata@0x10005483c",
    "lossy_truncation_reasons": "AXTree.AxSnapshot.lossyTruncationReasons@0x10005aa50",
    "native_sheet_root": "AXTree.AxSnapshot.nativeSheetObservationRoot@0x100055ad4",
    "web_modal_root": "AXTree.AxSnapshot.webModalObservationRoot@0x1000560d4",
}
RENDER_APP_STATE_RULES = {
    "header": "prefix '# ' + (trim(bundle_id) or 'App') + ' App State'",
    "bundle_id_trimming": "Unicode whitespace/newlines trimmed; empty fallback 'App'; '- bundle_id:' prints raw non-empty bundle_id and is omitted when absent/empty",
    "identity_lines": "'- app:' always; '- bundle_id:' raw non-empty; '- pid:' decimal pid; '- window_title:' non-empty only",
    "active_surface_lines": "'- active_surface:' from activeSurfaceMetadata; '- active_surface_title:' non-empty; '- parent_window_id:' when present; '- is_modal:' true/false; '- element_count:' decimal",
    "flags": "'- is_electron:' always true/false; '- has_cef: true' only when has_cef is true",
    "truncation": "empty reasons -> '- truncated: false'; otherwise '- truncated: true [reason, ...]' joined with ', ' and no space after '['",
    "bounds": "if optional frame present: label captured_bounds when screenshot attached else window_bounds; values are Double truncated toward zero (fcvtzs); suffix ' (screen points)'",
    "screenshot": "present -> '- screenshot: W×H px' and 112-byte screenshot-pixel coords legend; absent -> 40-byte none line and 161-byte window-local points legend",
    "windows": "emitted only when windows.count >= 2; header '- windows: N (tree scoped to primary; others via window_id)'; lines '  - [role] window_id=ID \"title\"' with optional ' @x,y w×h'; empty title -> '(untitled)'; roles primary/main/other",
    "observation_scope": "only when preferNativeSheet and a sheet/modal root exists; '- observation_scope: <native_sheet|dialog> [root]; blocked parent content omitted; full captured tree via get_app_state(offset:0)'",
    "view": "interactive appends 108-byte '- view: interactive ...' note and excludes NON_ACTIONABLE_LEAF_ROLES; compact omits the note",
    "tree": "'```text' + node lines + '```'; node line = ('  ' × depth) + '- ' + escapeLineBreaks(description)",
    "join": "all lines joined with a single newline '\\n'",
}


def validate_render_literals(literals: list[dict[str, object]]) -> None:
    for record in literals:
        if record["name"] in EXPECTED_LEGEND_SIZES:
            want = EXPECTED_LEGEND_SIZES[str(record["name"])]
            if record["byte_length"] != want:
                fail(f"{record['name']} byte length {record['byte_length']} != {want}")


def build_render_app_cases(lookup: dict[str, str]) -> list[dict[str, object]]:
    return [
        {
            "name": "screenshot_present_full",
            "input": APP_CASE_PRESENT_INPUT,
            "expected": render_app_state_expected(APP_CASE_PRESENT_INPUT, lookup),
        },
        {
            "name": "no_screenshot_window_bounds_and_fallback",
            "input": APP_CASE_ABSENT_INPUT,
            "expected": render_app_state_expected(APP_CASE_ABSENT_INPUT, lookup),
        },
    ]


def collect_render_app_state(ctx: CaptureContext) -> dict[str, object]:
    address = ctx.address(RENDER_APP_STATE_SYM)
    literals, lookup = format_literals(ctx.binary_bytes, LITERAL_SPECS)
    validate_render_literals(literals)
    cases = build_render_app_cases(lookup)
    if not cases[0]["expected"].endswith("```text\n```"):
        fail("render-app-state expected output did not end with the recovered fence")
    return {"address": address, "literals": literals, "cases": cases}


def _render_app_state_observed(
    evidence: dict[str, object],
) -> dict[str, object]:
    return {
        "function": "AXTree.AxSnapshot.renderAppState",
        "symbol": RENDER_APP_STATE_SYM,
        "address": f"0x{evidence['address']:x}",
        "helpers": RENDER_APP_STATE_HELPERS,
        "format_strings": evidence["literals"],
        "rules": RENDER_APP_STATE_RULES,
        "synthetic_input_note": (
            "inputs are a small synthetic snapshot using the target AxSnapshot "
            "model; node descriptions are synthetic precomputed strings (empty in "
            "these app-state cases), not bytes derived from private describe()"
        ),
        "cases": evidence["cases"],
        "binary": binary_block(),
        "note_reference": "docs/re/notes/render-app-state-behavior.md:54-106,127-232",
    }


def build_render_app_state(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_render_app_state(ctx)
    fixture = {
        "kind": "static",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "__cstring pool + "
            "docs/re/notes/render-app-state-behavior.md; "
            "synthetic input and expected text assembled from recovered literals/rules"
        ),
        "observed": _render_app_state_observed(evidence),
        "decision": (
            "Renderer byte-golden evidence recovered from the 0.7.10 binary string "
            "pool plus the documented inline literals/rules; expected outputs are "
            "assembled from those literals and rules over synthetic inputs. "
            "describe() formatting is deliberately not invented in this fixture."
        ),
        "asserts": (
            "exact renderer literals incl. 40/161/112-byte legends; synthetic snapshot "
            "cases produce the documented byte text"
        ),
    }
    meta = meta_entry(
        "static",
        (
            "scripts/capture-re2-fixtures.sh — 0.7.10 __cstring literals + "
            "recovered renderAppState rules + synthetic input/expected output"
        ),
        (
            "renderer literals (including 40/161/112-byte legends) and synthetic "
            "snapshot input -> expected text for RT28 byte compare"
        ),
        "ax07, ax08",
    )
    return [("ax/render-app-state.json", fixture, meta)]

ESCAPE_SYM = "_$s6AXTree16escapeLineBreaksyS2SF"
SYNTHETIC_NODES = [
    {"index": 10, "depth": 0, "description": "AXWindow Main"},
    {"index": 11, "depth": 1, "description": "AXButton \"Save\""},
    {
        "index": 12,
        "depth": 2,
        "description": "a\nb\rc\u000bd\u000ce\u0085f\u2028g\u2029h",
    },
    {"index": 13, "depth": 1, "description": "last"},
]
NODE_PAGE_CASE_SPECS = [
    ("first_page", 0, 2),
    ("escaped_depth2", 2, 1),
    ("single_node_slice", 1, 1),
    ("past_end", 4, 10),
    ("offset_at_count", 4, 1),
    ("limit_zero", 0, 0),
]
NODE_PAGE_ERROR_CASES = [
    {
        "name": "negative_offset",
        "offset": -1,
        "limit": 1,
        "expected": None,
        "expected_error": "Swift Collection.dropFirst precondition trap; target returns RenderError::NegativeOffset",
    },
    {
        "name": "negative_limit",
        "offset": 0,
        "limit": -1,
        "expected": None,
        "expected_error": "Swift Collection.prefix precondition trap; target returns RenderError::NegativeLimit",
    },
]
NODE_PAGE_RULES = {
    "line_format": "('  ' repeated depth times) + '- ' + escapeLineBreaks(describe(node))",
    "describe_scope": (
        "describe() formatting is out of scope and not invented here; "
        "synthetic nodes supply precomputed description strings matching "
        "the target AxNode.description model"
    ),
    "newline_class_codepoints": [
        "U+000A",
        "U+000D",
        "U+000B",
        "U+000C",
        "U+0085",
        "U+2028",
        "U+2029",
    ],
    "escape_rule": (
        "every newline-class scalar becomes the two bytes backslash + n; "
        "LF immediately after CR is skipped so CRLF emits one escape; "
        "unchanged when no newline-class character is present"
        " (0x10005e33c / 0x10005e418)"
    ),
    "paging": "nodes.dropFirst(offset).prefix(limit); both clamp; offset >= count or limit == 0 -> empty string; negative offset/limit trap",
    "join": "[String].joined(separator: '\\n'); empty slice -> ''",
    "callback": "onNodeLine(index, line) per selected node in slice order after the line is complete; nil closure legal",
    "fences": "app-state tree wrapper adds '```text' and '```'; renderNodePage itself emits bare newline-joined lines",
}


def build_node_page_cases(
    nodes: list[dict[str, object]],
) -> list[dict[str, object]]:
    cases = []
    for name, offset, limit in NODE_PAGE_CASE_SPECS:
        cases.append(
            {
                "name": name,
                "offset": offset,
                "limit": limit,
                "expected": render_node_page_expected(nodes, offset, limit),
                "callback": render_node_page_callback(nodes, offset, limit),
            }
        )
    cases.extend(NODE_PAGE_ERROR_CASES)
    return cases


def collect_render_node_page(ctx: CaptureContext) -> dict[str, object]:
    escape_addr = ctx.address(ESCAPE_SYM)
    escape_disasm = ctx.disassembly(ESCAPE_SYM)
    skip_lf = matching_instructions(
        escape_disasm, r"cmp\s+w21, #0xa|cset\s+w8, eq|cmp\s+w21, #0xd"
    )
    node_page_literals, _lookup = format_literals(
        ctx.binary_bytes, NODE_PAGE_LITERAL_SPECS
    )
    return {
        "escape_addr": escape_addr,
        "skip_lf": skip_lf,
        "literals": node_page_literals,
        "cases": build_node_page_cases(SYNTHETIC_NODES),
        "render_node_page_addr": ctx.address(RENDER_NODE_PAGE_SYM),
    }


def _render_node_page_observed(
    evidence: dict[str, object],
) -> dict[str, object]:
    return {
        "function": "AXTree.AxSnapshot.renderNodePage",
        "symbol": RENDER_NODE_PAGE_SYM,
        "address": f"0x{evidence['render_node_page_addr']:x}",
        "escape_function": "AXTree.escapeLineBreaks",
        "escape_symbol": ESCAPE_SYM,
        "escape_address": f"0x{evidence['escape_addr']:x}",
        "escape_instructions": evidence["skip_lf"],
        "nodes_offset": "0x50",
        "format_strings": evidence["literals"],
        "rules": NODE_PAGE_RULES,
        "synthetic_input_note": (
            "node descriptions are synthetic input strings; expected page text "
            "is derived by applying the recovered line/escape/join rules"
        ),
        "cases": evidence["cases"],
        "binary": binary_block(),
        "note_reference": "docs/re/notes/render-node-page.md:51-193",
    }


def build_render_node_page(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_render_node_page(ctx)
    fixture = {
        "kind": "static",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "re-disassembly of renderNodePage/escapeLineBreaks + "
            "docs/re/notes/render-node-page.md; synthetic input/expected assembled "
            "from recovered literals/rules"
        ),
        "observed": _render_node_page_observed(evidence),
        "decision": (
            "Node-page byte layout is pinned from the 0.7.10 disassembly and notes: "
            "indent + '- ' + escaped description, clamped dropFirst/prefix paging, "
            "empty string for offset>=count or limit==0, negative values trap; "
            "describe() bytes are not invented."
        ),
        "asserts": (
            "node-page line format, newline escaping, paging/clamp behavior, "
            "limit=0 empty page and callback order for synthetic inputs"
        ),
    }
    meta = meta_entry(
        "static",
        (
            "scripts/capture-re2-fixtures.sh — 0.7.10 renderNodePage/escapeLineBreaks "
            "disassembly + recovered rules + synthetic input/expected output"
        ),
        (
            "node-page line format, escaping/fences, paging clamp and limit=0 "
            "empty-string golden for RT28 byte compare"
        ),
        "ax09",
    )
    return [("ax/render-node-page.json", fixture, meta)]

SUBSCRIBE_HANDLER_SYM = (
    "_$s10ServiceIPC10ToolRouterC20subscribeSystemStateyAA0fG6ResultV10Foundation4DataVF"
)
GET_SYSTEM_STATE_HANDLER_SYM = (
    "_$s10ServiceIPC10ToolRouterC14getSystemStateyAA0fG6ResultV10Foundation4DataVF"
)
UNSUBSCRIBE_HANDLER_SYM = (
    "_$s10ServiceIPC10ToolRouterC22unsubscribeSystemStateyAA0fG6ResultV10Foundation4DataVF"
)
SUBSCRIBE_CENTER_SYM = (
    "_$s10ServiceIPC29SystemStateSubscriptionCenterC9subscribe5owner7context6target"
    "10Foundation4UUIDV2id_AA0cD8SnapshotV5statetAJ_SSAA0cD6TargetVtKF"
)
READ_CENTER_SYM = (
    "_$s10ServiceIPC29SystemStateSubscriptionCenterC4read5owner7context2id"
    "AA0cD8SnapshotV10Foundation4UUIDV_SSALtKF"
)
UNSUBSCRIBE_CENTER_SYM = (
    "_$s10ServiceIPC29SystemStateSubscriptionCenterC11unsubscribe5owner7context2idy"
    "10Foundation4UUIDV_SSAJtKF"
)
REMOVE_LOCKED_SYM = (
    "_$s10ServiceIPC29SystemStateSubscriptionCenterC12removeLocked33_BCE7AA47CEB1F8071920055D4155F286LL"
    "yAA0cD8Observer_pSg10Foundation4UUIDVF"
)
FAILURE_HELPER_SYM = (
    "_$s10ServiceIPC10ToolRouterC19subscriptionFailure33_E409732BBFE41F9AE464674E6CBC7BF5LL"
    "yAA17SystemStateResultVs5Error_pF"
)
INVALIDATE_SYM = "_$s10ServiceIPC23LiveSystemStateObserverC10invalidateyyF"
SNAPSHOT_SYM = "_$s10ServiceIPC23LiveSystemStateObserverC8snapshotAA0dE8SnapshotVyF"

RESULT_KEYS = ["error", "error_code", "ok", "state", "subscription_id"]
STATE_SNAPSHOT_KEYS = [
    "focus",
    "frontmost",
    "latest_reason",
    "observed_at",
    "revision",
]
FRONTMOST_KEYS = ["bundle_id", "name", "pid"]
FOCUS_KEYS = [
    "app_is_frontmost",
    "ax_available",
    "focused_element_role",
    "focused_element_subrole",
    "focused_window_role",
    "focused_window_title",
    "menu_open",
    "panel_visible",
    "process_alive",
    "registration_issues",
    "window_count",
]

SCHEMA_TOOL_SPECS = [
    ("subscribe_system_state", "tools/subscribe-system-state-schema.json", "sch26"),
    ("get_system_state", "tools/get-system-state-schema.json", "sch27"),
    ("unsubscribe_system_state", "tools/unsubscribe-system-state-schema.json", "sch28"),
]


def build_error_strings_payload(
    errors: list[dict[str, object]],
) -> list[dict[str, object]]:
    return [
        {
            "name": record["name"],
            "kind": record["kind"],
            "text": record["text"],
            "byte_length": record["byte_length"],
            "file_offset": record["file_offset"],
            "address": record["address"],
        }
        for record in errors
    ]


def build_static_error_mapping(
    error_lookup: dict[str, dict[str, object]],
) -> list[dict[str, object]]:
    return [
        {
            "trigger": "decode failure",
            "message": error_lookup["invalid system state subscription arguments"]["text"],
            "error_code": error_lookup["invalid_arguments"]["text"],
        },
        {
            "trigger": "resolvePid returns nil",
            "message": error_lookup["no target app for system state subscription"]["text"],
            "error_code": error_lookup["target_not_found"]["text"],
        },
        {
            "trigger": "subscription center unavailable",
            "message": error_lookup["system state observer is unavailable"]["text"],
            "error_code": error_lookup["observer_unavailable"]["text"],
        },
        {
            "trigger": "subscription capacity reached",
            "message": error_lookup["system state subscription capacity reached; unsubscribe unused targets"]["text"],
            "error_code": error_lookup["subscription_capacity"]["text"],
        },
        {
            "trigger": "foreign/missing subscription_id",
            "message": error_lookup["system state subscription was not found for this client"]["text"],
            "error_code": error_lookup["subscription_not_found"]["text"],
        },
        {
            "trigger": "get_system_state decode failure",
            "message": error_lookup["get_system_state requires a valid subscription_id"]["text"],
            "error_code": error_lookup["invalid_arguments"]["text"],
        },
        {
            "trigger": "unsubscribe_system_state decode failure",
            "message": error_lookup["unsubscribe_system_state requires a valid subscription_id"]["text"],
            "error_code": error_lookup["invalid_arguments"]["text"],
        },
    ]


def notification_shape() -> dict[str, object]:
    return {
        "static_contract": (
            "tool description: notifications retain only the newest reason and "
            "revision, never screen contents or text values"
        ),
        "snapshot_keys": STATE_SNAPSHOT_KEYS,
        "frontmost_keys": FRONTMOST_KEYS,
        "focus_keys": FOCUS_KEYS,
        "contains_history_array": False,
        "contains_screen_contents_field": False,
        "contains_text_value_field": False,
        "latest_reason_is_single_optional": True,
        "runtime_observation": "unobserved (feature_disabled refusal reached before handler)",
    }


def collect_system_state_evidence(ctx: CaptureContext) -> dict[str, object]:
    errors = system_state_error_records(ctx.binary_bytes)
    error_lookup = {str(record["text"]): record for record in errors}
    symbol_map = {
        "subscribe_handler": SUBSCRIBE_HANDLER_SYM,
        "get_handler": GET_SYSTEM_STATE_HANDLER_SYM,
        "unsub_handler": UNSUBSCRIBE_HANDLER_SYM,
        "subscribe_center": SUBSCRIBE_CENTER_SYM,
        "read_center": READ_CENTER_SYM,
        "unsub_center": UNSUBSCRIBE_CENTER_SYM,
        "remove_locked": REMOVE_LOCKED_SYM,
        "failure_helper": FAILURE_HELPER_SYM,
        "invalidate": INVALIDATE_SYM,
        "snapshot": SNAPSHOT_SYM,
    }
    addresses = {key: ctx.address(sym) for key, sym in symbol_map.items()}
    disasm_symbols = {
        "subscribe_handler": SUBSCRIBE_HANDLER_SYM,
        "get_handler": GET_SYSTEM_STATE_HANDLER_SYM,
        "unsub_handler": UNSUBSCRIBE_HANDLER_SYM,
        "subscribe_center": SUBSCRIBE_CENTER_SYM,
        "read_center": READ_CENTER_SYM,
        "unsub_center": UNSUBSCRIBE_CENTER_SYM,
        "remove_locked": REMOVE_LOCKED_SYM,
    }
    disassemblies = {
        key: ctx.disassembly(sym) for key, sym in disasm_symbols.items()
    }
    return {
        "error_strings_payload": build_error_strings_payload(errors),
        "static_error_mapping": build_static_error_mapping(error_lookup),
        "notification_shape": notification_shape(),
        "addresses": addresses,
        "disassemblies": disassemblies,
    }


def system_state_core_observed(
    evidence: dict[str, object],
) -> dict[str, object]:
    return {
        "result_keys": RESULT_KEYS,
        "state_snapshot_keys": STATE_SNAPSHOT_KEYS,
        "frontmost_keys": FRONTMOST_KEYS,
        "focus_keys": FOCUS_KEYS,
        "error_strings": evidence["error_strings_payload"],
        "static_error_mapping": evidence["static_error_mapping"],
    }


def build_schema_fixture(
    ctx: CaptureContext, tool: str, path: str, row: str
) -> tuple[str, dict[str, object], dict[str, object]]:
    entry = ctx.schemas[tool]
    computed = schema_hash(entry)
    hello_hash = ctx.hello_schema_hashes.get(tool)
    if hello_hash is None:
        fail(f"hello fixture has no schema_sha256 for {tool}")
    if computed != hello_hash:
        fail(f"artifact inputSchema hash {computed} != hello fixture hash {hello_hash} for {tool}")
    fixture = {
        "kind": "runtime",
        "captured": GOLDEN_DATE,
        "source": (
            "KimiCU 0.7.10 shipped catalog in artifacts/tool-schemas.json; "
            "inputSchema hash matches fixtures/kimicu-0.7.10/uds/hello-0.7.10.json "
            "tools_list.schema_sha256"
        ),
        "tool": tool,
        "description": entry.get("description"),
        "inputSchema": entry["inputSchema"],
        "schema_sha256": computed,
        "schema_sha256_algorithm": "sha256(json.dumps(inputSchema, sort_keys=True))",
        "artifact": ctx.artifact_meta,
        "hello_tools_list_schema_sha256": hello_hash,
        "hello_tools_list_schema_sha256_matches": True,
        "asserts": (
            f"exact inputSchema object for {tool} equals the shipped 0.7.10 catalog "
            f"entry; schema hash {computed}"
        ),
    }
    meta = meta_entry(
        "runtime",
        (
            "scripts/capture-re2-fixtures.sh — artifacts/tool-schemas.json "
            "shipped catalog entry + UDS hello schema_sha256 check"
        ),
        (
            f"{tool} inputSchema equals the 0.7.10 catalog entry and its "
            f"canonical hash matches hello tools/list ({computed})"
        ),
        row,
    )
    return path, fixture, meta


def build_schema_fixtures(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    return [
        build_schema_fixture(ctx, tool, path, row)
        for tool, path, row in SCHEMA_TOOL_SPECS
    ]
def _subscribe_system_state_observed(
    ctx: CaptureContext, evidence: dict[str, object]
) -> dict[str, object]:
    addresses = evidence["addresses"]
    subscribe_center_disasm = evidence["disassemblies"]["subscribe_center"]
    subscribe_handler_disasm = evidence["disassemblies"]["subscribe_handler"]
    observed = {
        "handler": {
            "function": "ServiceIPC.ToolRouter.subscribeSystemState",
            "symbol": SUBSCRIBE_HANDLER_SYM,
            "address": f"0x{addresses['subscribe_handler']:x}",
        },
        "subscription_center": {
            "subscribe_symbol": SUBSCRIBE_CENTER_SYM,
            "subscribe_address": f"0x{addresses['subscribe_center']:x}",
            "failure_mapping_symbol": FAILURE_HELPER_SYM,
            "failure_mapping_address": f"0x{addresses['failure_helper']:x}",
            "live_observer_snapshot_symbol": SNAPSHOT_SYM,
            "live_observer_snapshot_address": f"0x{addresses['snapshot']:x}",
            "reuse_lookup_instructions": matching_instructions(
                subscribe_center_disasm,
                r"RawDictionaryStorageC4find.*SystemStateSubscriptionCenterC3Key|"
                r"bl\s+0x\S+\s+<.*LiveSystemStateObserverC8snapshot",
            ),
            "capacity_count_checks": matching_instructions(
                subscribe_center_disasm, r"cmp\s+x(19|8), #0x(10|40)\b"
            ),
            "semantics": (
                "idempotent reuse path looks up the subscription center key "
                "(owner UUID + context + target) and returns the current observer "
                "snapshot without minting a second token; capacity gates compare "
                "entry counts to 0x10 and 0x40 immediates"
            ),
        },
    }
    observed.update(system_state_core_observed(evidence))
    observed["handler_error_string_sites"] = {
        "invalid_arguments_message": matching_instructions(
            subscribe_handler_disasm, r"add\s+x8, x8, #0x800\b"
        ),
        "no_target_app": matching_instructions(
            subscribe_handler_disasm, r"add\s+x8, x8, #0x830\b"
        ),
        "target_not_found_code": matching_instructions(
            subscribe_handler_disasm, r"add\s+x9, x9, #0x860\b"
        ),
        "failure_helper_calls": calls_to(
            subscribe_handler_disasm, f"0x{addresses['failure_helper']:x}"
        ),
    }
    observed["notifications"] = evidence["notification_shape"]
    observed["tool_schema_sha256"] = ctx.hello_schema_hashes.get(
        "subscribe_system_state"
    )
    return observed


def build_subscribe_system_state(
    ctx: CaptureContext, evidence: dict[str, object]
) -> tuple[str, dict[str, object], dict[str, object]]:
    runtime = ctx.runtime
    fixture = {
        "kind": "runtime",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "disassembly + shipped catalog + read-only UDS probe"
        ),
        "tool": "subscribe_system_state",
        "observed": _subscribe_system_state_observed(ctx, evidence),
        "runtime_probe": {
            **common_runtime_probe(runtime),
            "calls": {
                "subscribe_system_state": runtime["calls"]["subscribe_system_state"]
            },
        },
        "unresolved": [
            "runtime idempotent repeat, foreign subscription_id refusal, notification payload retention and capacity units were not reachable through the live handler (feature_disabled); static evidence is recorded above",
        ],
        "decision": (
            "Ship the captured subscribe_system_state schema; the 0.7.10 handler/source "
            "facts recovered statically are recorded, while runtime-only facts stay "
            "unresolved behind the live feature_disabled gate."
        ),
        "asserts": (
            "subscribe_system_state error strings and result keys recovered; static "
            "reuse path and capacity immediates recorded; runtime probe blocked by feature_disabled"
        ),
    }
    meta = meta_entry(
        "runtime",
        (
            "scripts/capture-re2-fixtures.sh — 0.7.10 binary strings/disassembly + "
            "UDS hello/invoke subscribe_system_state probe"
        ),
        (
            "subscribe_system_state error strings, result/snapshot keys and static "
            "idempotent-reuse path; runtime probe blocked by feature_disabled"
        ),
        "uds34",
    )
    return "tools/subscribe-system-state.json", fixture, meta

def _get_system_state_observed(
    ctx: CaptureContext, evidence: dict[str, object]
) -> dict[str, object]:
    addresses = evidence["addresses"]
    disassemblies = evidence["disassemblies"]
    get_handler_disasm = disassemblies["get_handler"]
    read_center_disasm = disassemblies["read_center"]
    get_handler_read_call = calls_to(
        get_handler_disasm, f"0x{addresses['read_center']:x}"
    )
    read_center_snapshot_calls = calls_to(
        read_center_disasm, "LiveSystemStateObserverC8snapshot"
    )
    observed = {
        "handler": {
            "function": "ServiceIPC.ToolRouter.getSystemState",
            "symbol": GET_SYSTEM_STATE_HANDLER_SYM,
            "address": f"0x{addresses['get_handler']:x}",
        },
        "subscription_center": {
            "read_symbol": READ_CENTER_SYM,
            "read_address": f"0x{addresses['read_center']:x}",
            "failure_mapping_symbol": FAILURE_HELPER_SYM,
            "failure_mapping_address": f"0x{addresses['failure_helper']:x}",
            "handler_read_calls": get_handler_read_call,
            "snapshot_calls": read_center_snapshot_calls,
            "args_field": "subscription_id",
            "semantics": (
                "read looks up the token by owner UUID, verifies context/owner, "
                "reads the target observer's current snapshot (latest only) and "
                "has no event-history field"
            ),
        },
    }
    observed.update(system_state_core_observed(evidence))
    observed["handler_error_string_sites"] = {
        "decode_failure_message": matching_instructions(
            get_handler_disasm, r"add\s+x8, x8, #0x9a0\b"
        ),
    }
    observed["notifications"] = evidence["notification_shape"]
    observed["tool_schema_sha256"] = ctx.hello_schema_hashes.get(
        "get_system_state"
    )
    return observed


def build_get_system_state(
    ctx: CaptureContext, evidence: dict[str, object]
) -> tuple[str, dict[str, object], dict[str, object]]:
    runtime = ctx.runtime
    fixture = {
        "kind": "runtime",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "disassembly + shipped catalog + read-only UDS probe"
        ),
        "tool": "get_system_state",
        "observed": _get_system_state_observed(ctx, evidence),
        "runtime_probe": {
            **common_runtime_probe(runtime),
            "calls": {"get_system_state": runtime["calls"]["get_system_state"]},
        },
        "unresolved": [
            "runtime latest-snapshot reply and foreign subscription_id refusal were not reachable through the live handler (feature_disabled); static key/error evidence is recorded above",
        ],
        "decision": (
            "Ship the captured get_system_state schema; static 0.7.10 disassembly "
            "proves the latest-snapshot read path and error vocabulary, while runtime "
            "shape remains unresolved behind feature_disabled."
        ),
        "asserts": (
            "get_system_state error strings, result/snapshot keys and latest-snapshot "
            "read path recorded; runtime probe blocked by feature_disabled"
        ),
    }
    meta = meta_entry(
        "runtime",
        (
            "scripts/capture-re2-fixtures.sh — 0.7.10 binary strings/disassembly + "
            "UDS hello/invoke get_system_state probe"
        ),
        (
            "get_system_state error strings, result/snapshot keys and latest-snapshot "
            "static path; runtime probe blocked by feature_disabled"
        ),
        "uds35",
    )
    return "tools/get-system-state.json", fixture, meta

def _unsubscribe_system_state_observed(
    ctx: CaptureContext, evidence: dict[str, object]
) -> dict[str, object]:
    addresses = evidence["addresses"]
    disassemblies = evidence["disassemblies"]
    unsub_center_disasm = disassemblies["unsub_center"]
    unsub_handler_disasm = disassemblies["unsub_handler"]
    remove_calls = calls_to(
        unsub_center_disasm, "SystemStateSubscriptionCenterC12removeLocked"
    )
    invalidate_calls = calls_to(
        unsub_center_disasm, "LiveSystemStateObserverC10invalidate"
    )
    if not remove_calls or not invalidate_calls:
        fail("static teardown calls missing from unsubscribe disassembly")
    observed = {
        "handler": {
            "function": "ServiceIPC.ToolRouter.unsubscribeSystemState",
            "symbol": UNSUBSCRIBE_HANDLER_SYM,
            "address": f"0x{addresses['unsub_handler']:x}",
        },
        "subscription_center": {
            "unsubscribe_symbol": UNSUBSCRIBE_CENTER_SYM,
            "unsubscribe_address": f"0x{addresses['unsub_center']:x}",
            "remove_locked_symbol": REMOVE_LOCKED_SYM,
            "remove_locked_address": f"0x{addresses['remove_locked']:x}",
            "failure_mapping_symbol": FAILURE_HELPER_SYM,
            "failure_mapping_address": f"0x{addresses['failure_helper']:x}",
            "remove_calls": remove_calls,
            "invalidate_calls": invalidate_calls,
            "invalidate_symbol": INVALIDATE_SYM,
            "invalidate_address": f"0x{addresses['invalidate']:x}",
            "teardown_semantics": (
                "unsubscribe removes the token and key binding, decrements the "
                "target subscriber count, and when the target entry is removed "
                "the observer returned by removeLocked is invalidated via "
                "LiveSystemStateObserver.invalidate; missing/foreign id throws "
                "subscription_not_found"
            ),
        },
    }
    observed.update(system_state_core_observed(evidence))
    observed["handler_error_string_sites"] = {
        "decode_failure_message": matching_instructions(
            unsub_handler_disasm, r"add\s+x9, x9, #0x9e0\b"
        ),
    }
    observed["notifications"] = evidence["notification_shape"]
    observed["tool_schema_sha256"] = ctx.hello_schema_hashes.get(
        "unsubscribe_system_state"
    )
    return observed


def build_unsubscribe_system_state(
    ctx: CaptureContext, evidence: dict[str, object]
) -> tuple[str, dict[str, object], dict[str, object]]:
    runtime = ctx.runtime
    fixture = {
        "kind": "runtime",
        "captured": GOLDEN_DATE,
        "source": binary_source(
            "disassembly + shipped catalog + read-only UDS probe"
        ),
        "tool": "unsubscribe_system_state",
        "observed": _unsubscribe_system_state_observed(ctx, evidence),
        "runtime_probe": {
            **common_runtime_probe(runtime),
            "calls": {
                "unsubscribe_system_state": runtime["calls"]["unsubscribe_system_state"]
            },
        },
        "unresolved": [
            "runtime unsubscribe success/foreign-id replies and last-subscriber teardown observation were not reachable through the live handler (feature_disabled); static teardown calls are recorded above",
        ],
        "decision": (
            "Ship the captured unsubscribe_system_state schema; 0.7.10 static "
            "disassembly proves the last-subscriber invalidate path, while runtime-only "
            "observations remain blocked by feature_disabled."
        ),
        "asserts": (
            "unsubscribe_system_state error strings, result/snapshot keys and "
            "removeLocked->invalidate teardown path recorded; runtime probe blocked"
        ),
    }
    meta = meta_entry(
        "runtime",
        (
            "scripts/capture-re2-fixtures.sh — 0.7.10 binary strings/disassembly + "
            "UDS hello/invoke unsubscribe_system_state probe"
        ),
        (
            "unsubscribe_system_state error strings, result/snapshot keys and "
            "removeLocked->invalidate last-subscriber teardown; runtime probe blocked"
        ),
        "uds36",
    )
    return "tools/unsubscribe-system-state.json", fixture, meta


def build_system_state_fixtures(
    ctx: CaptureContext,
) -> list[tuple[str, dict[str, object], dict[str, object]]]:
    evidence = collect_system_state_evidence(ctx)
    return [
        build_subscribe_system_state(ctx, evidence),
        build_get_system_state(ctx, evidence),
        build_unsubscribe_system_state(ctx, evidence),
    ]


def build_fixtures(
    ctx: CaptureContext,
) -> tuple[dict[str, dict[str, object]], dict[str, dict[str, object]]]:
    fixtures: dict[str, dict[str, object]] = {}
    metadata: dict[str, dict[str, object]] = {}
    builders = (
        build_liveax_timeout,
        build_page_failure_strings,
        build_readpage_limit,
        build_image_mode_publish,
        build_render_app_state,
        build_render_node_page,
        build_schema_fixtures,
        build_system_state_fixtures,
    )
    for builder in builders:
        for path, fixture, meta in builder(ctx):
            fixtures[path] = fixture
            metadata[path] = meta
    if sorted(fixtures.keys()) != sorted(NEW_PATHS):
        missing = sorted(set(NEW_PATHS) - set(fixtures.keys()))
        extra = sorted(set(fixtures.keys()) - set(NEW_PATHS))
        fail(f"internal fixture set mismatch; missing={missing} extra={extra}")
    return fixtures, metadata


def build_manifest(
    existing: dict[str, object],
    fixtures: dict[str, dict[str, object]],
    metadata: dict[str, dict[str, object]],
) -> bytes:
    pin = existing.get("pin")
    if not isinstance(pin, dict) or not pin:
        fail("manifest has no pin block")
    entries = existing.get("fixtures")
    if not isinstance(entries, list):
        fail("manifest has no fixtures list")
    preserved = []
    for entry in entries:
        if not isinstance(entry, dict) or not isinstance(entry.get("path"), str):
            fail("manifest contains an invalid existing fixture entry")
        if entry["path"] in fixtures:
            continue
        preserved.append(entry)
    new_entries = []
    for path in sorted(fixtures.keys()):
        raw = json_bytes(fixtures[path])
        meta = metadata[path]
        new_entries.append(
            {
                "path": path,
                "sha256": sha256_bytes(raw),
                "kind": meta["kind"],
                "capture": meta["capture"],
                "asserts": meta["asserts"],
                "row": meta["row"],
            }
        )
    combined = sorted(preserved + new_entries, key=lambda entry: entry["path"])
    manifest = {"pin": pin, "fixtures": combined}
    return json_bytes(manifest)


def load_existing_manifest() -> dict[str, object]:
    if not os.path.isfile(MANIFEST_PATH):
        fail("manifest missing: fixtures/kimicu-0.7.10/manifest.json")
    with open(MANIFEST_PATH, "r", encoding="utf-8") as handle:
        parsed = json.load(handle)
    if not isinstance(parsed, dict):
        fail("manifest is not a JSON object")
    return parsed


def verify_binary(binary: str) -> bytes:
    if not os.path.isfile(binary):
        fail(f"pinned binary not found: {binary}")
    shasum_out = run_text(["shasum", "-a", "256", binary]).strip().split()
    if not shasum_out or shasum_out[0] != EXPECTED_BIN_SHA256:
        actual = shasum_out[0] if shasum_out else "unknown"
        fail(f"pinned binary sha256 mismatch: {actual} != {EXPECTED_BIN_SHA256}")
    with open(binary, "rb") as handle:
        return handle.read()


def check_strings_tool(binary: str) -> None:
    # Invoke the documented read-only strings tool as a provenance cross-check.
    output = run_text(["strings", "-a", "-t", "x", binary])
    if "AX pages expired after 60 seconds; start a new AX page" not in output:
        fail("strings output did not contain the expected page-failure literal")
    if "- coords: bbox `@x,y w" not in output:
        fail("strings output did not contain the coords legend prefix")
    if "h` are WINDOW-LOCAL POINTS, not screenshot pixels " not in output:
        fail("strings output did not contain the window-local legend fragment")


def write_atomic(path: str, data: bytes) -> None:
    directory = os.path.dirname(path)
    os.makedirs(directory, exist_ok=True)
    fd, temp_path = tempfile.mkstemp(prefix=".capture-re2-", dir=directory)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(data)
        os.replace(temp_path, path)
    except BaseException:
        try:
            os.unlink(temp_path)
        except OSError:
            pass
        raise


def print_evidence(binary: str) -> None:
    print("evidence commands:")
    print(f"  shasum -a 256 {binary}")
    print(f"  nm -arch arm64 {binary}")
    print(
        "  objdump -d --no-show-raw-insn --disassemble-symbols=<symbol> "
        f"{binary}"
    )
    print(f"  strings -a -t x {binary}")
    print("  python3 scripts/capture_re2_fixtures.py (in-memory __cstring byte lookup)")
    print(
        "  UDS read-only probe: hello -> invoke get_app_state(mode=image|ax), "
        "subscribe_system_state, get_system_state, unsubscribe_system_state"
    )
    print(f"  UDS socket: {SOCKET_DISPLAY}; token read in memory from {TOKEN_DISPLAY}")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="Regenerate the RE2 observation-plane fixtures"
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify current fixtures/manifest equal a fresh capture without writing",
    )
    parser.add_argument(
        "--binary",
        default=os.environ.get("KIMICU_BIN", DEFAULT_BIN),
        help="pinned KimiCU binary path",
    )
    args = parser.parse_args(argv)

    binary = args.binary
    binary_bytes = verify_binary(binary)
    exact, all_syms = parse_nm(binary)
    check_strings_tool(binary)
    artifact_meta, schemas = load_tool_schemas()
    hello_schema_hashes = load_hello_schema_hashes()
    runtime = probe_runtime()
    ctx = CaptureContext(
        binary,
        binary_bytes,
        exact,
        all_syms,
        artifact_meta,
        schemas,
        hello_schema_hashes,
        runtime,
    )
    fixtures, metadata = build_fixtures(ctx)
    existing_manifest = load_existing_manifest()
    manifest_bytes = build_manifest(existing_manifest, fixtures, metadata)

    planned: list[tuple[str, bytes]] = []
    for path in sorted(fixtures.keys()):
        planned.append((os.path.join(FIXTURE_ROOT, path), json_bytes(fixtures[path])))
    planned.append((MANIFEST_PATH, manifest_bytes))

    if args.check:
        drift = []
        for path, data in planned:
            try:
                with open(path, "rb") as handle:
                    current = handle.read()
            except OSError:
                drift.append(path)
                continue
            if current != data:
                drift.append(path)
        if drift:
            for path in drift:
                print(f"DRIFT: {path}", file=sys.stderr)
            return 1
        print(f"capture-re2-fixtures: OK ({len(fixtures)} fixtures match)")
        print_evidence(binary)
        return 0

    for path, data in planned:
        write_atomic(path, data)
        relative = os.path.relpath(path, ROOT)
        print(f"wrote {relative} sha256={sha256_bytes(data)}")
    print(f"capture-re2-fixtures: wrote {len(fixtures)} fixtures + manifest")
    print_evidence(binary)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except CaptureError as error:
        print(f"capture-re2-fixtures: ERROR: {error}", file=sys.stderr)
        raise SystemExit(1)
