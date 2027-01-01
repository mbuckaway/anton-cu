//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

enum MotionRule {
    static let tokenDurations: Set<Double> = [0.12, 0.14, 0.18, 0.24, 0.28, 0.32]

    static func violations(in text: String) -> [String] {
        var result: [String] = []
        if text.contains("withAnimation") || text.contains(".animation("), !text.contains("accessibilityReduceMotion") {
            result.append("ungated animation")
        }
        let pattern = #"duration:\s*([0-9]*\.?[0-9]+)"#
        if let regex = try? NSRegularExpression(pattern: pattern) {
            let source = text as NSString
            let matches = regex.matches(in: text, range: NSRange(location: 0, length: source.length))
            for match in matches where match.numberOfRanges > 1 {
                let raw = source.substring(with: match.range(at: 1))
                if let value = Double(raw), !tokenDurations.contains(value) {
                    result.append("duration \(raw)")
                }
            }
        }
        return result
    }
}

struct MotionTests {
    @Test("production sources use only Motion-token durations and gate transitions")
    func productionMotionScan() throws {
        for (name, text) in try ScanRule.productionSources() {
            #expect(MotionRule.violations(in: text).isEmpty, "\(name)")
        }
    }

    @Test("a numeric duration and an ungated transition fail the scan")
    func plantedMotionViolationFails() {
        let planted = "withAnimation(.easeIn(duration: 0.5)) { showing = true }"
        let violations = MotionRule.violations(in: planted)
        #expect(violations.contains("ungated animation"))
        #expect(violations.contains("duration 0.5"))
    }

    @Test("AntonMotion disables animation when Reduce Motion is on")
    func antonMotionHonorsReduceMotion() {
        #expect(AntonMotion.animation(0.18, reduceMotion: true) == nil)
        #expect(AntonMotion.animation(0.18, reduceMotion: false) != nil)
    }

    @Test("a Reduce Motion gated token duration passes")
    func gatedTokenDurationPasses() {
        let source = """
        @Environment(\\.accessibilityReduceMotion) private var reduceMotion
        withAnimation(reduceMotion ? nil : .timingCurve(0.25, 0.1, 0.25, 1, duration: 0.18)) {}
        """
        #expect(MotionRule.violations(in: source).isEmpty)
    }
}
