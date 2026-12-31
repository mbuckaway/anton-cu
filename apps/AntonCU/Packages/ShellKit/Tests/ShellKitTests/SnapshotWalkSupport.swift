//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

struct SnapshotNode: Equatable {
    let identifier: String
    let role: String
    let x: Int
    let y: Int
    let width: Int
    let height: Int

    var goldenLine: String {
        "\(identifier)|\(role)"
    }

    var frameLine: String {
        "\(identifier)|\(role)|\(x),\(y),\(width),\(height)"
    }
}

struct SnapshotLayout: Equatable {
    let nodes: [SnapshotNode]
    let contentHeight: Int
    let clampedIdentifiers: Set<String>
}

enum SnapshotError: Error, Equatable {
    case missingRegistryRole(String)
    case missingMeasuredHeight(String)
    case contentExceedsRouteHeight(route: String, contentHeight: Int, routeHeight: Int)
    case accessibilityIDMismatch(expected: Set<String>, actual: Set<String>)
}

extension SnapshotWalker {
    /// Route 03 renders the onboarding card and the permission guide as two 430-wide panels
    /// separated by `Space.xl`; each panel stacks its own controls and must fit the route height.
    static func measuredTwoColumnLayout(
        route: Route, controls: [ControlSpec], roles: [String: String]
    ) throws -> SnapshotLayout {
        let padding = Layout.padding
        let spacing = Layout.spacing
        let columnWidth = Int(Size.onboardingCardWidth.rounded())
        let gap = Int(Space.xl.rounded())
        let height = max(1, Int(route.height.rounded()))
        let contentWidth = max(1, columnWidth - padding * 2)
        var allNodes: [SnapshotNode] = []
        var maxContentHeight = 0
        for (index, column) in RouteControls.columns(for: route).enumerated() {
            let columnIDs = Set(column.map(\.a11y))
            let visible = controls.filter { columnIDs.contains($0.a11y) && $0.isVisible }
            let offsetX = index * (columnWidth + gap)
            var rows: [Row] = []
            for spec in visible {
                guard let role = roles[spec.a11y] else {
                    throw SnapshotError.missingRegistryRole(spec.a11y)
                }
                let measured = measureHeight(for: spec, routeWidth: CGFloat(columnWidth))
                rows.append(Row(identifier: spec.a11y, role: role, height: measured))
            }
            let contentHeight = padding + rows.reduce(0) { $0 + $1.height }
                + max(0, rows.count - 1) * spacing + padding
            if contentHeight > height {
                throw SnapshotError.contentExceedsRouteHeight(
                    route: route.slug, contentHeight: contentHeight, routeHeight: height
                )
            }
            maxContentHeight = max(maxContentHeight, contentHeight)
            var rawY = padding
            for row in rows {
                allNodes.append(SnapshotNode(
                    identifier: row.identifier, role: row.role,
                    x: offsetX + padding, y: rawY, width: contentWidth, height: row.height
                ))
                rawY += row.height + spacing
            }
        }
        return SnapshotLayout(
            nodes: allNodes, contentHeight: maxContentHeight, clampedIdentifiers: []
        )
    }

    static func layoutWidth(for route: Route) -> Int {
        route == .permissionsOnboarding
            ? Int(Size.onboardingCardWidth * 2 + Space.xl)
            : max(1, Int(route.width.rounded()))
    }

    static func assertLayout(
        _ nodes: [SnapshotNode], layout: SnapshotLayout, route: Route, width: Int, height: Int
    ) {
        if route == .permissionsOnboarding {
            assertTwoColumnLayout(nodes, layout: layout, height: height)
        } else {
            assertSingleColumnLayout(nodes, layout: layout, route: route, width: width, height: height)
        }
    }

    private static func assertTwoColumnLayout(
        _ nodes: [SnapshotNode], layout: SnapshotLayout, height: Int
    ) {
        let clamped = layout.clampedIdentifiers
        let columnWidth = Int(Size.onboardingCardWidth.rounded())
        let columnContentWidth = max(1, columnWidth - Layout.padding * 2)
        let secondX = columnWidth + Int(Space.xl.rounded()) + Layout.padding
        #expect(nodes.allSatisfy { node in
            node.width == columnContentWidth
                && (node.x == Layout.padding || node.x == secondX)
        })
        let columnPairs = zip(nodes, nodes.dropFirst()).filter { pair in
            pair.0.x == pair.1.x
                && !clamped.contains(pair.0.identifier) && !clamped.contains(pair.1.identifier)
        }
        #expect(columnPairs.allSatisfy { pair in
            pair.0.y <= pair.1.y && pair.0.y + pair.0.height <= pair.1.y
        })
        #expect(layout.contentHeight <= height)
        #expect(clamped.isEmpty)
    }

    private static func assertSingleColumnLayout(
        _ nodes: [SnapshotNode], layout: SnapshotLayout, route: Route, width: Int, height: Int
    ) {
        let clamped = layout.clampedIdentifiers
        let contentWidth = max(1, width - Layout.padding * 2)
        #expect(nodes.allSatisfy { $0.x == Layout.padding && $0.width == contentWidth })
        let unclampedPairs = zip(nodes, nodes.dropFirst()).filter { pair in
            !clamped.contains(pair.0.identifier) && !clamped.contains(pair.1.identifier)
        }
        #expect(unclampedPairs.allSatisfy { pair in
            pair.0.y <= pair.1.y && pair.0.y + pair.0.height <= pair.1.y
        })
        if !route.overflows, route.surface != .hud {
            #expect(layout.contentHeight <= height)
            #expect(clamped.isEmpty)
        }
        if route.surface == .hud {
            #expect(!clamped.isEmpty)
        }
        if route.overflows {
            #expect(nodes.allSatisfy { $0.y >= 0 && $0.y + $0.height <= height })
        }
    }
}
