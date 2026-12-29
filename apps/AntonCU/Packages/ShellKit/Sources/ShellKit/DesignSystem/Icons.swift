//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

enum IconName: String, CaseIterable, Sendable {
    case computer, browser, shield
    case shieldCheck = "shield-check"
    case gear
    case chevronLeft = "chevron-left"
    case chevronRight = "chevron-right"
    case check
    case checkCircle = "check-circle"
    case alert, key, eye, record, stop, trash, grip, download, package, lock, globe, refresh, copy, pin
    case x, sun, moon, grid
    case arrowRight = "arrow-right"
    case sparkle, plug, clock, external, user, list

    var symbolName: String {
        switch self {
        case .computer: "desktopcomputer"
        case .browser: "globe"
        case .shield: "shield"
        case .shieldCheck: "checkmark.shield"
        case .gear: "gearshape"
        case .chevronLeft: "chevron.left"
        case .chevronRight: "chevron.right"
        case .check: "checkmark"
        case .checkCircle: "checkmark.circle"
        case .alert: "exclamationmark.triangle"
        case .key: "key"
        case .eye: "eye"
        case .record: "record.circle"
        case .stop: "stop.fill"
        case .trash: "trash"
        case .grip: "line.3.horizontal"
        case .download: "square.and.arrow.down"
        case .package: "shippingbox"
        case .lock: "lock"
        case .globe: "network"
        case .refresh: "arrow.clockwise"
        case .copy: "doc.on.doc"
        case .pin: "pin"
        case .x: "xmark"
        case .sun: "sun.max"
        case .moon: "moon"
        case .grid: "square.grid.2x2"
        case .arrowRight: "arrow.right"
        case .sparkle: "sparkles"
        case .plug: "powerplug"
        case .clock: "clock"
        case .external: "arrow.up.right.square"
        case .user: "person"
        case .list: "list.bullet"
        }
    }

    var isAvailable: Bool {
        NSImage(systemSymbolName: symbolName, accessibilityDescription: nil) != nil
    }
}

struct IconView: View {
    let name: IconName
    var size: CGFloat = 16

    var body: some View {
        Group {
            if name.isAvailable {
                Image(systemName: name.symbolName)
                    .renderingMode(.template)
                    .resizable()
                    .scaledToFit()
            } else {
                Image(systemName: "circle")
                    .renderingMode(.template)
                    .resizable()
                    .scaledToFit()
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}
