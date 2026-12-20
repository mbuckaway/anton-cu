//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

public enum AntonCUResources {
    public static var bundle: Bundle {
        if Bundle.main.bundleIdentifier == "io.github.mbuckaway.anton-cu" {
            return .main
        }
        let host = Bundle(for: ResourceToken.self)
        if let url = host.resourceURL?.appendingPathComponent("AntonCU_AntonCU.bundle"), let bundle = Bundle(url: url) {
            return bundle
        }
        return .main
    }

    private final class ResourceToken: NSObject {}
}
