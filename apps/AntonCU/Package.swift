// swift-tools-version: 6.0
//
// Copyright (c) 2026. All rights reserved.
//
import PackageDescription

/// The shell is arm64-only on macOS 14; the gate builds it with --arch arm64.
let package = Package(
    name: "AntonCU",
    defaultLocalization: "en",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "AntonCU", targets: ["AntonCU"])],
    dependencies: [.package(path: "Packages/ShellKit")],
    targets: [
        .executableTarget(
            name: "AntonCU",
            dependencies: [.product(name: "ShellKit", package: "ShellKit")],
            resources: [.process("Resources")]
        ),
        .testTarget(
            name: "AntonCUTests",
            dependencies: ["AntonCU", .product(name: "ShellKit", package: "ShellKit")]
        ),
    ]
)
