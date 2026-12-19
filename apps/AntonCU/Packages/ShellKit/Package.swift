// swift-tools-version: 6.0
//
// Copyright (c) 2026. All rights reserved.
//
import PackageDescription

let package = Package(
    name: "ShellKit",
    platforms: [.macOS(.v14)],
    products: [.library(name: "ShellKit", targets: ["ShellKit"])],
    targets: [
        .target(name: "ShellKit"),
        .testTarget(name: "ShellKitTests", dependencies: ["ShellKit"]),
    ]
)
