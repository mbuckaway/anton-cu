//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

/// The panel route stack and the one remembered destination (not a history).
public struct PanelNavigation: Equatable, Sendable {
    public private(set) var stack: [Route]
    public private(set) var rememberedDestination: Route?

    public init() {
        stack = [.dashboard]
        rememberedDestination = nil
    }

    public var current: Route {
        stack.last ?? .dashboard
    }

    public mutating func reset(to route: Route = .dashboard) {
        stack = [route]
        rememberedDestination = nil
    }

    public mutating func push(_ route: Route) {
        guard route.isPanelRoute else { return }
        if stack.last == .settingsUpdates, route == .settingsUpdates {
            return
        }
        if current != route {
            rememberedDestination = current
        }
        stack.append(route)
    }

    @discardableResult
    public mutating func pop() -> Route {
        if stack.count > 1 {
            stack.removeLast()
        }
        return current
    }

    public mutating func remember(_ route: Route) {
        rememberedDestination = route
    }

    public mutating func clearRemembered() {
        rememberedDestination = nil
    }

    @discardableResult
    public mutating func restoreRemembered() -> Route? {
        guard let origin = rememberedDestination else { return nil }
        rememberedDestination = nil
        if stack.contains(origin) {
            while stack.count > 1, stack.last != origin {
                stack.removeLast()
            }
        } else if origin.isPanelRoute {
            stack.append(origin)
        }
        return origin
    }
}
