//
// Copyright (c) 2026. All rights reserved.
//
// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ShellKit",
    platforms: [.macOS(.v14)],
    products: [.library(name: "ShellKit", targets: ["ShellKit"])],
    targets: [
        .target(
            name: "ShellKit",
            resources: [.process("Resources")]
        ),
        .testTarget(name: "ShellKitTests", dependencies: ["ShellKit"]),
    ]
)
