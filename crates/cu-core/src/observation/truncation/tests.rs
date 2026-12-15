// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the truncation reason strings and their ordering.

use super::{TruncationReason, TruncationReasons};

mod ax {
    use super::{TruncationReason, TruncationReasons};

    #[test]
    fn ax03_truncation_reasons() {
        let strings: Vec<&str> = TruncationReason::ALL
            .iter()
            .map(|reason| reason.as_str())
            .collect();
        let mut reasons = TruncationReasons::new();
        let inserted = (
            reasons.insert(TruncationReason::TimeCap),
            reasons.insert(TruncationReason::RequestCancelled),
            reasons.insert(TruncationReason::MenuLayoutProbeBudget),
            reasons.insert(TruncationReason::ByteCap),
            reasons.insert(TruncationReason::DepthCap),
            reasons.insert(TruncationReason::TimeCap),
        );

        assert_eq!(
            strings,
            vec![
                "time_cap",
                "request_cancelled",
                "menu_layout_probe_budget",
                "byte_cap",
                "visit_cap",
                "depth_cap",
                "node_cap",
                "offscreen_filter",
            ]
        );
        assert_eq!(
            inserted,
            (true, true, true, true, true, false),
            "insert reports whether a reason was new"
        );
        assert_eq!(
            reasons.labels(),
            vec![
                "time_cap",
                "request_cancelled",
                "menu_layout_probe_budget",
                "byte_cap",
                "depth_cap",
            ],
            "reasons keep first-insertion order without duplicates"
        );
        assert_eq!(reasons.len(), 5);
    }
}

#[test]
fn test_truncation_reason_display_returns_the_exact_string() {
    let rendered: Vec<String> = TruncationReason::ALL
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        rendered,
        vec![
            "time_cap",
            "request_cancelled",
            "menu_layout_probe_budget",
            "byte_cap",
            "visit_cap",
            "depth_cap",
            "node_cap",
            "offscreen_filter",
        ]
    );
}

#[test]
fn test_truncation_reasons_new_is_empty() {
    let reasons = TruncationReasons::new();

    assert_eq!((reasons.is_empty(), reasons.len()), (true, 0));
}

#[test]
fn test_truncation_reasons_insert_keeps_first_insertion_order() {
    let mut reasons = TruncationReasons::new();

    let inserted = (
        reasons.insert(TruncationReason::ByteCap),
        reasons.insert(TruncationReason::TimeCap),
        reasons.insert(TruncationReason::DepthCap),
        reasons.insert(TruncationReason::TimeCap),
    );

    assert_eq!(inserted, (true, true, true, false));
    assert_eq!(reasons.labels(), vec!["byte_cap", "time_cap", "depth_cap"]);
    assert_eq!(
        reasons.as_slice(),
        &[
            TruncationReason::ByteCap,
            TruncationReason::TimeCap,
            TruncationReason::DepthCap,
        ]
    );
}

#[test]
fn test_truncation_reasons_contains_reports_membership() {
    let mut reasons = TruncationReasons::new();
    reasons.insert(TruncationReason::NodeCap);

    assert_eq!(
        (
            reasons.contains(TruncationReason::NodeCap),
            reasons.contains(TruncationReason::TimeCap),
        ),
        (true, false)
    );
}

#[test]
fn test_truncation_reasons_insert_all_keeps_every_reason_once() {
    let mut reasons = TruncationReasons::new();
    let inserted: Vec<bool> = TruncationReason::ALL
        .iter()
        .map(|reason| reasons.insert(*reason))
        .collect();

    assert_eq!(inserted, vec![true; 8]);
    assert_eq!(reasons.len(), TruncationReason::ALL.len());
    assert_eq!(reasons.labels().len(), TruncationReason::ALL.len());
}
