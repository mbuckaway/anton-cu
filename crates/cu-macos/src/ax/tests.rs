// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the traversal budget branches.

use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::observation::bounds;
use cu_core::observation::truncation::{TruncationReason, TruncationReasons};
use cu_core::platform::NodeAttrs;

use super::{TraversalBudget, TraversalMode, attribute_text_bytes};

fn fixed_clock(now: Duration, calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    clock
}

fn stepping_clock(calls: usize, start: Duration, step: Duration) -> MockClock {
    let mut clock = MockClock::new();
    let mut current = start;
    clock.expect_now().times(calls).returning(move || {
        let value = current;
        current = current.saturating_add(step);
        value
    });
    clock
}

fn visit_many(
    budget: &mut TraversalBudget<'_>,
    reasons: &mut TruncationReasons,
    count: usize,
) -> (usize, usize) {
    let mut accepted = 0;
    let mut rejected = 0;
    for _ in 0..count {
        if budget.visit(reasons) {
            accepted += 1;
        } else {
            rejected += 1;
        }
    }
    (accepted, rejected)
}

fn text_attrs(value: &str) -> NodeAttrs {
    NodeAttrs {
        value: Some(value.to_owned()),
        ..NodeAttrs::default()
    }
}

fn full_attrs() -> NodeAttrs {
    NodeAttrs {
        role: Some("ab".to_owned()),
        subrole: Some("c".to_owned()),
        title: Some("d".to_owned()),
        value: Some("e".to_owned()),
        description: Some("f".to_owned()),
        help: Some("g".to_owned()),
        url: Some("h".to_owned()),
        identifier: Some("i".to_owned()),
        actions: vec!["jk".to_owned(), "l".to_owned()],
        ..NodeAttrs::default()
    }
}

#[test]
fn test_ax_budget_new_reads_clock_once_and_adds_deadline() {
    let clock = fixed_clock(Duration::from_millis(250), 1);
    let cancelled = || false;

    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    assert_eq!(
        (budget.deadline(), budget.node_count()),
        (Duration::from_millis(5_250), 0)
    );
}

#[test]
fn test_ax_budget_deadline_saturates_at_duration_max() {
    let clock = fixed_clock(Duration::MAX, 1);
    let cancelled = || false;

    let budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);

    assert_eq!(budget.deadline(), Duration::MAX);
}

#[test]
fn test_ax_budget_standard_mode_can_continue_skips_deadline() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert_eq!((result, reasons.len()), (true, 0));
}

#[test]
fn test_ax_budget_cancel_wins_over_expired_deadline() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    budget.deadline = Duration::ZERO;
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_ax_budget_cancel_in_standard_mode_adds_request_cancelled() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_ax_budget_before_deadline_returns_true() {
    let clock = stepping_clock(2, Duration::ZERO, Duration::from_millis(4_999));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert_eq!((result, reasons.len()), (true, 0));
}

#[test]
fn test_ax_budget_at_deadline_adds_time_cap_once() {
    let clock = stepping_clock(2, Duration::ZERO, Duration::from_secs(5));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let first = budget.can_continue(&mut reasons);
    let second = budget.can_continue(&mut reasons);

    assert_eq!((first, second), (false, false));
    assert_eq!(reasons.labels(), vec!["time_cap"]);
}

#[test]
fn test_ax_budget_past_deadline_adds_time_cap() {
    let past = Duration::from_secs(5) + Duration::from_nanos(1);
    let clock = stepping_clock(2, Duration::ZERO, past);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["time_cap"]);
}

#[test]
fn test_ax_budget_visit_accepts_four_thousand_nodes_then_node_cap() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let outcome = visit_many(&mut budget, &mut reasons, 4_001);

    assert_eq!(outcome, (4_000, 1));
    assert_eq!(budget.node_count(), 4_000);
    assert_eq!(reasons.labels(), vec!["node_cap"]);
}

#[test]
fn test_ax_budget_accept_exact_byte_cap_succeeds_then_next_adds_byte_cap_once() {
    let clock = fixed_clock(Duration::ZERO, 3);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();
    let exact = text_attrs(&"é".repeat(bounds::MAX_ATTR_BYTES / 2));
    let one_more = text_attrs("a");

    let first = budget.accept(&exact, &mut reasons);
    let second = budget.accept(&one_more, &mut reasons);
    let third = budget.accept(&one_more, &mut reasons);

    assert_eq!((first, second, third), (true, false, false));
    assert_eq!(budget.text_bytes, bounds::MAX_ATTR_BYTES);
    assert_eq!(reasons.labels(), vec!["byte_cap"]);
}

#[test]
fn test_ax_budget_accept_counts_all_strings_and_actions() {
    let clock = fixed_clock(Duration::ZERO, 2);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.accept(&full_attrs(), &mut reasons);

    assert_eq!((result, budget.text_bytes), (true, 12));
    assert_eq!(reasons.len(), 0);
}

#[test]
fn test_ax_budget_accept_overflow_adds_byte_cap() {
    let clock = fixed_clock(Duration::ZERO, 2);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    budget.text_bytes = usize::MAX;
    let mut reasons = TruncationReasons::new();

    let result = budget.accept(&text_attrs("x"), &mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["byte_cap"]);
}

#[test]
fn test_ax_budget_accept_standard_mode_enforces_byte_cap_and_skips_deadline() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    budget.deadline = Duration::ZERO;
    let mut reasons = TruncationReasons::new();

    let under_cap = budget.accept(&text_attrs("x"), &mut reasons);
    budget.text_bytes = bounds::MAX_ATTR_BYTES;
    let over_cap = budget.accept(&text_attrs("x"), &mut reasons);

    assert_eq!((under_cap, over_cap), (true, false));
    assert_eq!(reasons.labels(), vec!["byte_cap"]);
}

#[test]
fn test_ax_budget_accept_deadline_first_reports_time_cap_not_byte_cap() {
    let clock = stepping_clock(2, Duration::ZERO, Duration::from_secs(5));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.accept(&text_attrs("x"), &mut reasons);

    assert!(!result);
    assert_eq!(budget.text_bytes, 0);
    assert_eq!(reasons.labels(), vec!["time_cap"]);
}

#[test]
fn test_ax_budget_accept_empty_attrs_keeps_zero_bytes() {
    let clock = fixed_clock(Duration::ZERO, 2);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.accept(&NodeAttrs::default(), &mut reasons);

    assert_eq!((result, budget.text_bytes, reasons.len()), (true, 0, 0));
}

#[test]
fn test_ax_budget_can_probe_menu_arms_one_second_window_once() {
    let clock = fixed_clock(Duration::ZERO, 6);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let first = budget.can_probe_menu(&mut reasons);
    let second = budget.can_probe_menu(&mut reasons);

    assert_eq!((first, second), (true, true));
    assert_eq!(budget.menu_deadline, Duration::from_secs(1));
    assert_eq!(
        (budget.menu_deadline_needs_arming, reasons.len()),
        (false, 0)
    );
}

#[test]
fn test_ax_budget_can_probe_menu_expired_window_adds_reason() {
    let clock = fixed_clock(Duration::from_secs(2), 3);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    budget.menu_deadline_needs_arming = false;
    budget.menu_deadline = Duration::from_secs(1);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_probe_menu(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["menu_layout_probe_budget"]);
}

#[test]
fn test_ax_budget_can_probe_menu_at_window_deadline_adds_reason() {
    let mut clock = MockClock::new();
    let mut values = [
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_secs(1),
    ]
    .into_iter();
    clock
        .expect_now()
        .times(4)
        .returning(move || values.next().unwrap_or(Duration::MAX));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_probe_menu(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["menu_layout_probe_budget"]);
}

#[test]
fn test_ax_budget_debug_omits_handles_and_shows_mode() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    let rendered = format!("{budget:?}");

    assert!(rendered.starts_with("TraversalBudget {"));
    assert!(rendered.contains("mode: Standard"));
    assert!(!rendered.contains("clock"));
    assert!(!rendered.contains("cancelled"));
}

#[test]
fn test_ax_budget_can_probe_menu_cancel_returns_cancelled() {
    let clock = fixed_clock(Duration::ZERO, 2);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_probe_menu(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_ax_budget_check_depth_accepts_63() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.check_depth(63, &mut reasons);

    assert_eq!((result, reasons.len()), (true, 0));
}

#[test]
fn test_ax_budget_check_depth_rejects_64() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.check_depth(64, &mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["depth_cap"]);
}

#[test]
fn test_ax_budget_uses_the_shared_bounds_constant_set() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    assert_eq!(
        (
            budget.bounds().max_nodes,
            budget.bounds().max_depth,
            budget.bounds().max_attr_bytes,
            budget.bounds().deadline,
            bounds::MAX_NODES,
            bounds::MAX_ATTR_BYTES,
        ),
        (
            4_000,
            63,
            2_097_152,
            Duration::from_secs(5),
            4_000,
            2_097_152,
        )
    );
}

#[test]
fn test_attribute_text_bytes_empty_keeps_base() {
    let result = attribute_text_bytes(&NodeAttrs::default(), 17);

    assert_eq!(result, Some(17));
}

#[test]
fn test_attribute_text_bytes_overflow_returns_none() {
    let result = attribute_text_bytes(&text_attrs("x"), usize::MAX);

    assert_eq!(result, None);
}

#[test]
fn test_ax_budget_visit_returns_false_when_cancelled() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.visit(&mut reasons);

    assert_eq!((result, budget.node_count()), (false, 0));
    assert_eq!(reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_budget_visit_sets_reason_only_for_node_cap() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let outcome = visit_many(&mut budget, &mut reasons, 1);

    assert_eq!(outcome, (1, 0));
    assert!(!reasons.contains(TruncationReason::NodeCap));
    assert_eq!(reasons.len(), 0);
}
