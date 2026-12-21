//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

struct PermissionValueTests {
    @Test("maps service permission tokens to the four UI states", arguments: [
        ("granted", PermissionValue.granted),
        ("denied", PermissionValue.missing),
        ("absent", PermissionValue.needsAction),
        ("not_required", PermissionValue.notRequired),
    ])
    func mapsServicePermissionTokens(token: String, expected: PermissionValue) {
        #expect(PermissionValue(json: JSONValue.string(token)) == expected)
    }

    @Test("maps Full Disk Access wire tokens to copy keys", arguments: [
        ("granted", "state.permission.granted"),
        ("denied", "state.permission.missing"),
        ("absent", "state.permission.needs-action"),
    ])
    func mapsFullDiskAccessCopyKeys(token: String, expected: String) {
        #expect(PermissionValue(json: JSONValue.string(token)).copyKey == expected)
    }

    @Test("reads Full Disk Access states from the four-field permission object", arguments: [
        ("granted", PermissionValue.granted),
        ("denied", PermissionValue.missing),
        ("absent", PermissionValue.needsAction),
    ])
    func readsFullDiskAccessFromSnapshot(token: String, expected: PermissionValue) {
        let snapshot = PermissionSnapshot(json: .object(["full_disk_access": .string(token)]))
        #expect(snapshot.fullDiskAccess == expected)
    }
}
