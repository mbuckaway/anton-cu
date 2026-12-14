//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import CoreGraphics
import Testing

struct StatusPanelLayoutTests {
    @Test("anchors the card to the top-right with the measured 420 width")
    func anchorsTopRight() {
        let frame = StatusPanelLayout.frame(visibleFrame: CGRect(x: 0, y: 0, width: 1440, height: 900))

        #expect(frame.origin.x == CGFloat(1440 - 420 - 8))
        #expect(frame.origin.y == 900 - StatusPanelLayout.cardHeight)
        #expect(frame.size == CGSize(width: 420, height: StatusPanelLayout.cardHeight))
    }

    @Test("clamps the card to the leading edge on a narrow display")
    func clampsToLeadingEdge() {
        let frame = StatusPanelLayout.frame(visibleFrame: CGRect(x: 100, y: 50, width: 400, height: 800))

        #expect(frame.origin.x == CGFloat(108))
        #expect(frame.origin.y == 850 - StatusPanelLayout.cardHeight)
    }

    @Test("states the app count with the right plural", arguments: zip([0, 1, 2], ["0 apps", "1 app", "2 apps"]))
    func appCountWording(appCount: Int, expected: String) {
        let text = StatusText.connected(runtimeVersion: "0.7.10", appCount: appCount)

        #expect(text == "Connected · runtime 0.7.10 · \(expected)")
    }
}
