//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

struct LineBudgetTests {
    @Test("production Swift sources stay within the 3,000-line budget")
    func productionLineBudget() throws {
        let count = try LineBudget.productionLineCount()

        #expect(count <= LineBudget.ceiling)
        #expect(count > 0)
    }

    @Test("the budget fails above 3,000 lines")
    func budgetBoundary() {
        #expect(LineBudget.withinBudget(3000))
        #expect(!LineBudget.withinBudget(3001))
        #expect(!LineBudget.withinBudget(4000))
    }
}
