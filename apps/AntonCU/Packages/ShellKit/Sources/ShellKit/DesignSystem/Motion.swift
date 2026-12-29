//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

enum AntonMotion {
    static func animation(_ duration: Double, reduceMotion: Bool) -> Animation? {
        reduceMotion ? nil : .timingCurve(0.25, 0.1, 0.25, 1, duration: duration)
    }
}
