//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

public enum AntonCUResources {
    public static var bundle: Bundle {
        resolve(main: .main, host: Bundle(for: ResourceToken.self))
    }

    static func resolve(main: Bundle, host: Bundle) -> Bundle {
        if main.bundleIdentifier == "io.github.mbuckaway.anton-cu" {
            return main
        }
        if let url = host.resourceURL?.appendingPathComponent("AntonCU_AntonCU.bundle") {
            return Bundle(url: url) ?? main
        }
        return main
    }

    private final class ResourceToken: NSObject {}
}
