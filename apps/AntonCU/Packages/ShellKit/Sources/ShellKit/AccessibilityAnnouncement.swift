//
// Copyright (c) 2026. All rights reserved.
//
import AppKit

@MainActor
public enum AccessibilityAnnouncement {
    public static func post(_ message: String) {
        guard let application = NSApp else { return }
        NSAccessibility.post(
            element: application,
            notification: .announcementRequested,
            userInfo: [
                .announcement: message,
                .priority: NSAccessibilityPriorityLevel.medium.rawValue,
            ]
        )
    }
}
