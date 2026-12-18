// SPDX-License-Identifier: LicenseRef-Proprietary
//
// input-observer.swift — synthetic AppKit observer for the RE4 input
// conformance harness. It creates one window with an editable text field,
// writes a ready line with its pid and window geometry, and appends every
// local NSEvent it receives as one JSON line. It never requests a TCC
// permission and never reads or writes user data.

import AppKit
import Foundation

func parseArgs() -> (logPath: String, selftest: Bool) {
    var logPath = NSTemporaryDirectory() + "input-observer.log"
    var selftest = false
    let args = CommandLine.arguments
    var index = 1
    while index < args.count {
        switch args[index] {
        case "--log":
            index += 1
            if index < args.count { logPath = args[index] }
        case "--selftest":
            selftest = true
        default:
            break
        }
        index += 1
    }
    return (logPath, selftest)
}

let options = parseArgs()
if !FileManager.default.fileExists(atPath: options.logPath) {
    FileManager.default.createFile(atPath: options.logPath, contents: nil)
}
guard let logHandle = FileHandle(forWritingAtPath: options.logPath) else {
    FileHandle.standardError.write(Data("input-observer: cannot open log\n".utf8))
    exit(2)
}

func writeLine(_ line: String) {
    logHandle.write(Data((line + "\n").utf8))
    try? logHandle.synchronize()
}

func escapeJSON(_ value: String) -> String {
    return value
        .replacingOccurrences(of: "\\", with: "\\\\")
        .replacingOccurrences(of: "\"", with: "\\\"")
        .replacingOccurrences(of: "\n", with: "\\n")
        .replacingOccurrences(of: "\r", with: "\\r")
        .replacingOccurrences(of: "\t", with: "\\t")
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)

let window = NSWindow(
    contentRect: NSRect(x: 240, y: 240, width: 480, height: 320),
    styleMask: [.titled, .closable],
    backing: .buffered,
    defer: false
)
window.title = "Anton-CU Observer"
let field = NSTextField(frame: NSRect(x: 20, y: 180, width: 440, height: 24))
field.placeholderString = "Anton-CU observer text field"
window.contentView?.addSubview(field)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(field)
DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
    app.activate(ignoringOtherApps: true)
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(field)
}

let mask: NSEvent.EventTypeMask = [
    .keyDown, .keyUp,
    .leftMouseDown, .leftMouseUp, .rightMouseDown, .rightMouseUp,
    .otherMouseDown, .otherMouseUp,
    .mouseMoved, .leftMouseDragged, .rightMouseDragged, .otherMouseDragged,
    .scrollWheel,
]

func eventFields(_ event: NSEvent) -> String {
    let type = event.type.rawValue
    let timestamp = String(format: "%.6f", ProcessInfo.processInfo.systemUptime)
    var parts: [String] = [
        "\"event\":\"nsevent\"",
        "\"type\":\(type)",
        "\"ts\":\(timestamp)",
    ]
    if type == 10 || type == 11 {
        let chars = escapeJSON(event.characters ?? "")
        parts.append("\"key_code\":\(event.keyCode)")
        parts.append("\"chars\":\"\(chars)\"")
    } else if type == 5 || type == 6 || type == 7 || type == 25 || type == 26 || type == 27 {
        let location = event.locationInWindow
        let screenPoint = window.convertPoint(toScreen: location)
        parts.append("\"button\":\(event.buttonNumber)")
        parts.append("\"location_x\":\(location.x)")
        parts.append("\"location_y\":\(location.y)")
        parts.append("\"screen_x\":\(screenPoint.x)")
        parts.append("\"screen_y\":\(screenPoint.y)")
    } else if type == 1 || type == 2 || type == 3 || type == 4 {
        let location = event.locationInWindow
        let screenPoint = window.convertPoint(toScreen: location)
        parts.append("\"button\":\(event.buttonNumber)")
        parts.append("\"click_count\":\(event.clickCount)")
        parts.append("\"location_x\":\(location.x)")
        parts.append("\"location_y\":\(location.y)")
        parts.append("\"screen_x\":\(screenPoint.x)")
        parts.append("\"screen_y\":\(screenPoint.y)")
    } else if type == 22 {
        let location = event.locationInWindow
        let screenPoint = window.convertPoint(toScreen: location)
        parts.append("\"scroll_x\":\(event.scrollingDeltaX)")
        parts.append("\"scroll_y\":\(event.scrollingDeltaY)")
        parts.append("\"location_x\":\(location.x)")
        parts.append("\"location_y\":\(location.y)")
        parts.append("\"screen_x\":\(screenPoint.x)")
        parts.append("\"screen_y\":\(screenPoint.y)")
    }
    return "{" + parts.joined(separator: ",") + "}"
}

let monitor = NSEvent.addLocalMonitorForEvents(matching: mask) { event in
    writeLine(eventFields(event))
    return event
}
_ = monitor

let screenHeight = NSScreen.screens.first?.frame.height ?? 0
let frame = window.frame
let cgY = screenHeight - (frame.origin.y + frame.height)
let pid = ProcessInfo.processInfo.processIdentifier
writeLine(
    "observer-ready pid=\(pid) window=\(window.windowNumber) " +
    "cg_x=\(Int(frame.origin.x)) cg_y=\(Int(cgY)) " +
    "width=\(Int(frame.width)) height=\(Int(frame.height))"
)

if options.selftest {
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
        writeLine("observer-selftest-fire")
        if let event = NSEvent.keyEvent(
            with: .keyUp,
            location: .zero,
            modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            characters: "a",
            charactersIgnoringModifiers: "a",
            isARepeat: false,
            keyCode: 0
        ) {
            writeLine("observer-selftest-event")
            app.sendEvent(event)
        } else {
            writeLine("observer-selftest-nil")
        }
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 1.0) {
    writeLine("observer-alive")
}

withExtendedLifetime(monitor) {
    app.run()
}
