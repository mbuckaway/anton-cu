#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-Proprietary
"""Capture the RE4 runtime input fixtures from the pinned KimiCU 0.7.10 service.

Drives the running KimiCU 0.7.10 service over its local Unix socket with the
synthetic AppKit observer as the target app, records the observer event trace
and the sanitized tool reply, and writes fixture JSON. Never prints or stores
the runtime token, clipboard contents, or any user data: clipboard state is
recorded only as a hash/length, and event traces carry only the test events.
Default output is a draft directory; --write-fixtures writes into
fixtures/kimicu-0.7.10/input and updates manifest.json with hashes.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import socket
import struct
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE_ROOT = os.path.join(ROOT, "fixtures", "kimicu-0.7.10")
FIXTURE_INPUT = os.path.join(FIXTURE_ROOT, "input")
MANIFEST_PATH = os.path.join(FIXTURE_ROOT, "manifest.json")
PINNED_BIN = "/Applications/KimiCU.app/Contents/MacOS/kimi-cu"
EXPECTED_SHA = "30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398"
SOCKET_PATH = os.path.expanduser("~/Library/Application Support/KimiCU/runtime.sock")
TOKEN_PATH = os.path.expanduser("~/Library/Application Support/KimiCU/runtime.token")
SOCKET_DISPLAY = "~/Library/Application Support/KimiCU/runtime.sock"
TOKEN_DISPLAY = "~/Library/Application Support/KimiCU/runtime.token"


class Blocked(Exception):
    """A runtime precondition prevented capture (never guess a fixture)."""


def fail(message: str) -> "None":
    print(f"capture-re4-fixtures: {message}", file=sys.stderr)
    raise SystemExit(1)


def sha256_file(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_pinned_binary() -> str:
    if not os.path.isfile(PINNED_BIN):
        fail(f"pinned KimiCU binary missing at {PINNED_BIN}")
    actual = sha256_file(PINNED_BIN)
    if actual != EXPECTED_SHA:
        fail(f"KimiCU binary sha256 {actual} != pinned {EXPECTED_SHA}")
    return actual


def uds_send(sock: socket.socket, obj: dict) -> None:
    body = json.dumps(obj, separators=(",", ":")).encode("utf-8")
    sock.sendall(struct.pack("<I", len(body)) + body)


def uds_recv(sock: socket.socket) -> dict:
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
    decoded = json.loads(body.decode("utf-8"))
    if not isinstance(decoded, dict):
        fail("runtime reply was not a JSON object")
    return decoded


class Oracle:
    def __init__(self) -> None:
        if not os.path.exists(SOCKET_PATH):
            fail(f"runtime socket missing at {SOCKET_DISPLAY}; start KimiCU 0.7.10 and enable Computer app access")
        try:
            with open(TOKEN_PATH, "rb") as handle:
                token = handle.read().decode("utf-8").strip()
        except OSError:
            fail("could not read the runtime token")
        if not token:
            fail("runtime token is empty")
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(15.0)
        try:
            self.sock.connect(SOCKET_PATH)
            uds_send(
                self.sock,
                {
                    "type": "hello",
                    "protocol": "KimiCU-UDS-1",
                    "versions": [1],
                    "token": token,
                    "client_name": "re4-fixture-capture",
                },
            )
            hello = uds_recv(self.sock)
        except OSError as exc:
            try:
                self.sock.close()
            except OSError:
                pass
            raise Blocked(
                f"cannot reach the KimiCU 0.7.10 service at {SOCKET_DISPLAY}: {exc}; "
                "start KimiCU 0.7.10 and enable Computer app access"
            ) from exc
        if hello.get("ok") is not True or hello.get("runtime_version") != "0.7.10":
            fail("runtime hello did not confirm KimiCU 0.7.10")
        session_id = hello.get("session_id")
        if not isinstance(session_id, str) or not session_id:
            fail("runtime hello reply carried no session_id")
        self.session_id = session_id
        self.counter = 0

    def invoke(self, method: str, arguments: dict) -> dict:
        self.counter += 1
        request_id = f"re4-capture-{os.getpid()}-{self.counter}-{method}"
        uds_send(
            self.sock,
            {
                "type": "invoke",
                "id": request_id,
                "request_id": request_id,
                "session_id": self.session_id,
                "method": method,
                "arguments": arguments,
                "deadline_ms": 5000,
            },
        )
        reply = uds_recv(self.sock)
        if reply.get("request_id") != request_id:
            fail(f"runtime reply did not echo request_id for {method}")
        return reply

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


SAFE_VALUE_KEYS = (
    "ok",
    "verified",
    "verification_required",
    "effect",
    "message",
    "used_backend",
    "foreground_changed",
    "user_intervened",
    "window_id",
    "window_ready",
    "reused_existing",
    "stage",
    "ax_ms",
    "capture_ms",
    "permission_ms",
    "queue_ms",
)


def sanitize_reply(reply: dict, keep_values: tuple[str, ...] = ()) -> dict:
    value = reply.get("value")
    kept = {}
    if isinstance(value, dict):
        for key in (*SAFE_VALUE_KEYS, *keep_values):
            if key in value and key not in kept and isinstance(value[key], (str, int, float, bool, type(None))):
                kept[key] = value[key]
    return {
        "ok": reply.get("ok"),
        "error_code": reply.get("error_code"),
        "error": reply.get("error"),
        "reply_keys": sorted(reply.keys()),
        "value_keys": sorted(value.keys()) if isinstance(value, dict) else [],
        "value": kept,
    }


def read_events(log_path: str, offset: int) -> tuple[list[dict], int]:
    try:
        with open(log_path, "r", encoding="utf-8", errors="replace") as handle:
            content = handle.read()
    except OSError:
        return [], offset
    if len(content) <= offset:
        return [], offset
    events = []
    for line in content[offset:].splitlines():
        if '"event":"nsevent"' not in line:
            continue
        try:
            parsed = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(parsed, dict):
            events.append(parsed)
    return events, len(content)


def collect_events(log_path: str, start_offset: int, wait_seconds: float) -> tuple[list[dict], int]:
    deadline = time.time() + wait_seconds
    all_events, offset = [], start_offset
    while time.time() < deadline:
        events, offset = read_events(log_path, offset)
        all_events.extend(events)
        if all_events:
            # Give paired up/move events a short tail window.
            time.sleep(0.15)
            tail, offset = read_events(log_path, offset)
            all_events.extend(tail)
            break
        time.sleep(0.05)
    return all_events, offset


def clipboard_fingerprint() -> dict:
    try:
        completed = subprocess.run(["/usr/bin/pbpaste"], capture_output=True, timeout=5)
    except (OSError, subprocess.SubprocessError):
        return {"available": False}
    data = completed.stdout if completed.returncode == 0 else b""
    return {
        "available": completed.returncode == 0,
        "length": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def today() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d")


def write_fixture(
    name: str,
    row: str,
    payload: dict,
    draft_dir: str | None,
    write_fixtures: bool,
    capture: str,
    asserts: str,
) -> str:
    target_dir = FIXTURE_INPUT if write_fixtures else (draft_dir or FIXTURE_INPUT)
    os.makedirs(target_dir, exist_ok=True)
    path = os.path.join(target_dir, name)
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2, ensure_ascii=False)
        handle.write("\n")
    digest = sha256_file(path)
    if write_fixtures:
        with open(MANIFEST_PATH, "r", encoding="utf-8") as handle:
            manifest = json.load(handle)
        fixtures = manifest.setdefault("fixtures", [])
        rel = f"input/{name}"
        entry = {
            "path": rel,
            "sha256": digest,
            "kind": "runtime",
            "capture": capture,
            "asserts": asserts,
            "row": row,
        }
        replaced = False
        for index, existing in enumerate(fixtures):
            if existing.get("path") == rel:
                fixtures[index] = entry
                replaced = True
                break
        if not replaced:
            fixtures.append(entry)
        with open(MANIFEST_PATH, "w", encoding="utf-8") as handle:
            json.dump(manifest, handle, indent=2, ensure_ascii=False)
            handle.write("\n")
    return path


def window_for(oracle: Oracle, observer_pid: int) -> dict:
    reply = oracle.invoke("list_windows", {"pid": observer_pid})
    if reply.get("ok") is not True:
        code = reply.get("error_code")
        error = reply.get("error")
        if code == "feature_disabled":
            raise Blocked(
                "KimiCU Computer app access is off: enable it in the Kimi Computer Use "
                "menu (and grant KimiCU its own app-control/Screen Recording permissions), then re-run "
                f"({error})"
            )
        raise Blocked(f"list_windows refused for the observer: {code}: {error}")
    value = reply.get("value") if isinstance(reply.get("value"), dict) else {}
    windows = value.get("windows") if isinstance(value, dict) else None
    if not isinstance(windows, list) or not windows:
        raise Blocked("list_windows returned no observer window")
    window = windows[0]
    if not isinstance(window, dict) or "window_id" not in window:
        raise Blocked("list_windows window entry has no window_id")
    return window


def observer_geometry(log_path: str) -> dict:
    with open(log_path, "r", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if line.startswith("observer-ready "):
                fields = {}
                for token in line.strip().split()[1:]:
                    if "=" in token:
                        key, value = token.split("=", 1)
                        fields[key] = value
                return fields
    return {}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--observer-pid", type=int, required=True)
    parser.add_argument("--observer-log", required=True)
    parser.add_argument("--timeout-ms", type=int, default=3000)
    parser.add_argument("--write-fixtures", action="store_true")
    parser.add_argument("--draft-dir", default=None)
    parser.add_argument("--electron-pid", type=int, default=None)
    parser.add_argument("--electron-index", type=int, default=1)
    parser.add_argument("--fixtures", default="all", help="comma list: all or names")
    opts = parser.parse_args()

    binary_sha = verify_pinned_binary()
    wait_seconds = max(0.5, opts.timeout_ms / 1000.0)
    wanted = {part.strip() for part in opts.fixtures.split(",") if part.strip()}
    all_wanted = "all" in wanted

    try:
        oracle = Oracle()
    except Blocked as exc:
        print(f"capture-re4-fixtures: blocked: {exc}", file=sys.stderr)
        return 1
    captures: list[tuple[str, str, str, str, str]] = []
    skipped: list[str] = []
    blocked: list[str] = []
    try:
        window = window_for(oracle, opts.observer_pid)
        window_id = int(window["window_id"])
        geometry = observer_geometry(opts.observer_log)
        cg_x = int(geometry.get("cg_x", "240"))
        cg_y = int(geometry.get("cg_y", "240"))
        width = int(geometry.get("width", "480"))
        height = int(geometry.get("height", "320"))
        cx = cg_x + width // 2
        cy = cg_y + height // 2

        observation = oracle.invoke(
            "get_app_state",
            {"pid": opts.observer_pid, "window_id": window_id, "mode": "full"},
        )
        obs_value = observation.get("value") if isinstance(observation.get("value"), dict) else {}
        if observation.get("ok") is not True:
            raise Blocked(
                f"get_app_state refused for the observer: {observation.get('error_code')}: {observation.get('error')}"
            )
        snapshot_id = obs_value.get("snapshot_id")
        screenshot_id = obs_value.get("screenshot_id")
        shot_width = int(obs_value.get("screenshot_width") or width)
        shot_height = int(obs_value.get("screenshot_height") or height)
        shot_cx = shot_width // 2
        shot_cy = shot_height // 2

        def reobserve_ax() -> int:
            reply = oracle.invoke(
                "get_app_state", {"pid": opts.observer_pid, "mode": "ax"}
            )
            value = reply.get("value") if isinstance(reply.get("value"), dict) else {}
            return len(value.get("nodes") or [])

        base = {
            "kind": "runtime",
            "captured": today(),
            "source": f"KimiCU 0.7.10 runtime UDS probe over {SOCKET_DISPLAY}; synthetic AppKit observer; pinned binary sha256 {binary_sha}",
        }

        def run_case(name: str, method: str, arguments: dict, row: str, asserts: str,
                     keep: tuple[str, ...] = (), event_kinds: tuple[int, ...] | None = None,
                     require_ok: bool = True, pre: dict | None = None,
                     post_snapshot=None, extra: dict | None = None,
                     allow_empty_events: bool = False) -> None:
            nonlocal_offset[0] = os.path.getsize(opts.observer_log) if os.path.exists(opts.observer_log) else 0
            reply = oracle.invoke(method, arguments)
            events, _ = collect_events(opts.observer_log, nonlocal_offset[0], wait_seconds)
            if event_kinds is not None:
                events = [e for e in events if e.get("type") in event_kinds]
            response = sanitize_reply(reply, keep_values=keep)
            if require_ok and reply.get("ok") is not True:
                blocked.append(f"{name}: {method} refused: {reply.get('error_code')}: {reply.get('error')}")
                return
            if not events and not allow_empty_events:
                blocked.append(f"{name}: no observer events observed after {method}")
                return
            observed = {
                "request": {"method": method, "arguments": arguments},
                "response": response,
                "events": events,
            }
            if pre is not None:
                observed["pre"] = pre
            if post_snapshot is not None:
                observed["post"] = post_snapshot() if callable(post_snapshot) else post_snapshot
            if extra:
                observed.update(extra)
            payload = dict(base)
            payload["scenario"] = name
            payload["observed"] = observed
            payload["evidence"] = {
                "binary": PINNED_BIN,
                "binary_sha256": binary_sha,
                "token_handling": f"read from {TOKEN_DISPLAY} into memory and sent only in the hello frame; never printed or persisted",
                "observer_log": os.path.basename(opts.observer_log),
            }
            path = write_fixture(
                f"{name}.json", row, payload, opts.draft_dir,
                opts.write_fixtures, f"scripts/input-conformance.sh --capture-fixtures ({method} runtime UDS probe)", asserts,
            )
            captures.append((name, row, path, asserts, response.get("error_code") or "ok"))

        nonlocal_offset = [0]

        if all_wanted or "click-delivery" in wanted or "U-29" in wanted:
            click_args = {"pid": opts.observer_pid, "window_id": window_id,
                          "x": shot_cx, "y": shot_cy, "count": 2,
                          "button": "left", "hold_ms": 80, "hover_ms": 30}
            if isinstance(screenshot_id, str):
                click_args["screenshot_id"] = screenshot_id
            if isinstance(snapshot_id, str):
                click_args["snapshot_id"] = snapshot_id
            run_case(
                "click-delivery", "click", click_args,
                "U-29", "click delivery event trace: count, mouse down/up timestamps, hold and hover timing",
                event_kinds=(1, 2, 25, 26),
            )

        if all_wanted or "drag-synthetic" in wanted or "U-33" in wanted:
            drag_args = {"pid": opts.observer_pid, "window_id": window_id,
                         "from_x": max(10, shot_cx - 60), "from_y": max(10, shot_cy - 40),
                         "to_x": min(shot_width - 10, shot_cx + 60),
                         "to_y": min(shot_height - 10, shot_cy + 40),
                         "hold_ms": 40, "steps": 4, "step_ms": 10}
            if isinstance(screenshot_id, str):
                drag_args["screenshot_id"] = screenshot_id
            run_case(
                "drag-synthetic", "drag", drag_args,
                "U-33", "drag bgDrag fallback and synthetic event sequence",
                event_kinds=(1, 2, 6, 25, 26),
            )

        if all_wanted or "activate-window-effect" in wanted or "U-35" in wanted:
            try:
                reobserve_ax()
                run_case(
                    "activate-window-effect", "activate_window",
                    {"pid": opts.observer_pid},
                    "U-35", "exact effect bytes on the wire from activate_window",
                    keep=("effect",), allow_empty_events=True,
                )
            except Blocked as exc:
                blocked.append(f"activate-window-effect: {exc}")

        if all_wanted or "key-batch-timing" in wanted or "U-30" in wanted:
            reobserve_ax()
            run_case(
                "key-batch-timing", "press_key",
                {"pid": opts.observer_pid, "window_id": window_id, "keys": "a b c d"},
                "U-30", "press_key batch dispatch timestamps and key down/up event order",
                event_kinds=(10, 11),
            )

        if all_wanted or "paste-delivery" in wanted or "U-32" in wanted:
            before = clipboard_fingerprint()
            reobserve_ax()
            run_case(
                "paste-delivery", "paste",
                {"pid": opts.observer_pid, "window_id": window_id,
                 "text": "anton-conformance-paste", "format": "text"},
                "U-32", "paste delivery event trace, clipboard restore and identity revalidation",
                pre={"clipboard": before},
                post_snapshot=clipboard_fingerprint,
                event_kinds=(10, 11, 9, 8),
                allow_empty_events=True,
            )

        if all_wanted or "set-value-electron" in wanted or "U-31" in wanted:
            if opts.electron_pid is None:
                skipped.append(
                    "set-value-electron: no Electron target; pass --electron-pid and --electron-index"
                )
            else:
                reply = oracle.invoke(
                    "set_value",
                    {"pid": opts.electron_pid, "index": opts.electron_index,
                     "value": "anton-conformance"},
                )
                response = sanitize_reply(reply)
                if reply.get("ok") is not True:
                    blocked.append(
                        f"set-value-electron: set_value refused: {reply.get('error_code')}: {reply.get('error')}"
                    )
                else:
                    payload = dict(base)
                    payload["scenario"] = "set-value-electron"
                    payload["observed"] = {
                        "request": {"method": "set_value", "pid": opts.electron_pid,
                                    "index": opts.electron_index, "value": "anton-conformance"},
                        "response": response,
                    }
                    payload["evidence"] = {
                        "binary": PINNED_BIN,
                        "binary_sha256": binary_sha,
                        "electron_caveat": "set_value order (staged vs AXWRITE_FIRST) is visible in the reply/revalidation timing; no Electron event trace is captured",
                    }
                    path = write_fixture(
                        "set-value-electron.json", "U-31", payload, opts.draft_dir,
                        opts.write_fixtures,
                        "scripts/input-conformance.sh --capture-fixtures (set_value Electron runtime probe)",
                        "Electron staged replacement vs AX-write order and readback",
                    )
                    captures.append(("set-value-electron", "U-31", path, "ok", "ok"))
    except Blocked as exc:
        oracle.close()
        print(f"capture-re4-fixtures: blocked: {exc}", file=sys.stderr)
        return 1
    finally:
        oracle.close()

    print(f"capture-re4-fixtures: socket: {SOCKET_DISPLAY}")
    print(f"capture-re4-fixtures: output: {'fixtures/kimicu-0.7.10/input (manifest updated)' if opts.write_fixtures else (opts.draft_dir or '(draft dir default)')}")
    for name, row, path, asserts, state in captures:
        print(f"capture-re4-fixtures: captured {name}.json ({row}) -> {path} [{state}]")
    for item in skipped:
        print(f"capture-re4-fixtures: skipped: {item}")
    for item in blocked:
        print(f"capture-re4-fixtures: blocked: {item}")
    if blocked:
        return 1
    if not captures and not skipped:
        fail("no fixtures were captured")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
