// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the burst-context decision ladder (RE4 RT47).

use std::sync::Mutex;
use std::time::Duration;

use crate::platform::WindowBounds;

use super::{
    BurstContextKey, BurstContextPolicy, BurstContextSnapshot, BurstDecision,
    DEFAULT_TTL_MILLISECONDS, FRAME_EPSILON, FrameProbe, INVALIDATE_MASK, SKIP_MASK, TTL_ENV,
    TTL_PROVENANCE_ENV, apply_decision, decide, frame_matches, ttl_milliseconds, verify_after,
};

const PID: i32 = 42;
const WINDOW_ID: i64 = 9;
const CONTEXT: &str = "ctx-1";
const REFRESHED: Duration = Duration::from_millis(1_000);
const NOW: Duration = Duration::from_millis(1_500);
const ANCHOR: u64 = 7;

const FRAME: WindowBounds = WindowBounds {
    x: 100.0,
    y: 200.0,
    width: 400.0,
    height: 300.0,
};

fn burst_fixture(name: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = format!(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/kimicu-0.7.10/input/{name}"
        ),
        name = name
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn key() -> BurstContextKey {
    BurstContextKey {
        pid: PID,
        window_id: WINDOW_ID,
        observation_context: CONTEXT.to_owned(),
    }
}

fn snapshot() -> BurstContextSnapshot {
    BurstContextSnapshot {
        pid: PID,
        window_id: WINDOW_ID,
        observation_context: CONTEXT.to_owned(),
        refreshed_at: REFRESHED,
        anchor_generation: ANCHOR,
        frame: FRAME,
    }
}

fn policy() -> BurstContextPolicy {
    BurstContextPolicy::new(2000)
}

fn live() -> FrameProbe {
    FrameProbe::Live(FRAME)
}

fn zero_no_window() -> FrameProbe {
    FrameProbe::NoWindow(WindowBounds {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    })
}

fn nonzero_no_window() -> FrameProbe {
    FrameProbe::NoWindow(WindowBounds {
        x: 1.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    })
}

mod r#in {
    use super::*;

    #[test]
    fn in22_burst_decision_ladder() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let fixture = burst_fixture("burst-clock.json")?;
        let observed = &fixture["observed"];
        let evidence = &fixture["evidence"];
        let policy = policy();
        let cached = snapshot();
        let key = key();

        // Act — one call per ladder arm in source order
        let disabled = decide(
            &BurstContextPolicy::new(0),
            Some(&cached),
            &key,
            NOW,
            false,
            ANCHOR,
            live(),
        );
        let verify = decide(&policy, Some(&cached), &key, NOW, true, ANCHOR, live());
        let no_context = decide(&policy, None, &key, NOW, false, ANCHOR, live());
        let key_changed = decide(
            &policy,
            Some(&cached),
            &BurstContextKey {
                pid: PID + 1,
                ..key.clone()
            },
            NOW,
            false,
            ANCHOR,
            live(),
        );
        let expired = decide(
            &policy,
            Some(&cached),
            &key,
            Duration::from_millis(3_000),
            false,
            ANCHOR,
            live(),
        );
        let anchor = decide(&policy, Some(&cached), &key, NOW, false, ANCHOR + 1, live());
        let frame = decide(
            &policy,
            Some(&cached),
            &key,
            NOW,
            false,
            ANCHOR,
            FrameProbe::Live(WindowBounds { x: 103.0, ..FRAME }),
        );
        let gone = decide(
            &policy,
            Some(&cached),
            &key,
            NOW,
            false,
            ANCHOR,
            nonzero_no_window(),
        );
        let reuse = decide(&policy, Some(&cached), &key, NOW, false, ANCHOR, live());

        // Assert — fixture-gated clock source (U-50)
        assert_eq!(fixture["kind"], "static");
        assert_eq!(observed["clock_source"], "CFAbsoluteTimeGetCurrent");
        assert_eq!(observed["clock_kind"], "wall-clock");
        assert_eq!(observed["decide_reads_clock"], false);
        assert_eq!(observed["monotonic_uptime_in_ttl_math"], false);
        assert_eq!(
            observed["scheduler"]["expiry_compare_uses"],
            "CFAbsoluteTimeGetCurrent"
        );
        assert_eq!(
            evidence["binary_sha256"],
            "30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398"
        );
        assert_eq!(observed["callers"].as_array().map(Vec::len), Some(3));

        // Assert — decision order and tags 0..8
        assert_eq!(disabled, BurstDecision::Disabled);
        assert_eq!(verify, BurstDecision::VerifyAfter);
        assert_eq!(no_context, BurstDecision::NoContext);
        assert_eq!(key_changed, BurstDecision::KeyChanged);
        assert_eq!(expired, BurstDecision::Expired);
        assert_eq!(anchor, BurstDecision::AnchorInvalidated);
        assert_eq!(frame, BurstDecision::FrameChanged);
        assert_eq!(gone, BurstDecision::WindowGone);
        assert_eq!(reuse, BurstDecision::Reuse);
        assert_eq!(BurstDecision::Disabled.tag(), 0);
        assert_eq!(BurstDecision::NoContext.tag(), 1);
        assert_eq!(BurstDecision::Expired.tag(), 2);
        assert_eq!(BurstDecision::VerifyAfter.tag(), 3);
        assert_eq!(BurstDecision::KeyChanged.tag(), 4);
        assert_eq!(BurstDecision::AnchorInvalidated.tag(), 5);
        assert_eq!(BurstDecision::FrameChanged.tag(), 6);
        assert_eq!(BurstDecision::WindowGone.tag(), 7);
        assert_eq!(BurstDecision::Reuse.tag(), 8);
        assert_eq!(INVALIDATE_MASK, 0xF4);
        assert_eq!(SKIP_MASK, 0xB);
        assert_eq!(DEFAULT_TTL_MILLISECONDS, 2000);
        assert_eq!(FRAME_EPSILON, 2.0);
        assert_eq!(TTL_ENV, "ANTON_CU_BURST_CONTEXT_MS");
        assert_eq!(TTL_PROVENANCE_ENV, "KIMI_CU_BURST_CONTEXT_MS");
        assert_eq!(policy.ttl_milliseconds(), 2000);
        Ok(())
    }
}

#[test]
fn test_burst_ttl_missing_returns_default() {
    // Act
    let ttl = ttl_milliseconds(None);

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_ttl_blank_returns_default() {
    // Act
    let ttl = ttl_milliseconds(Some("  \n\t"));

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_ttl_trimmed_positive_returns_value() {
    // Act
    let ttl = ttl_milliseconds(Some(" 250 \n"));

    // Assert
    assert_eq!(ttl, 250);
}

#[test]
fn test_burst_ttl_plus_sign_returns_value() {
    // Act
    let ttl = ttl_milliseconds(Some("+250"));

    // Assert
    assert_eq!(ttl, 250);
}

#[test]
fn test_burst_ttl_negative_returns_no_clamp() {
    // Act
    let ttl = ttl_milliseconds(Some("-5"));

    // Assert
    assert_eq!(ttl, -5);
}

#[test]
fn test_burst_ttl_zero_returns_zero() {
    // Act
    let ttl = ttl_milliseconds(Some("0"));

    // Assert
    assert_eq!(ttl, 0);
}

#[test]
fn test_burst_ttl_invalid_returns_default() {
    // Act
    let ttl = ttl_milliseconds(Some("abc"));

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_ttl_bare_sign_returns_default() {
    // Act
    let ttl = ttl_milliseconds(Some("+"));

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_ttl_overflow_returns_default() {
    // Act
    let ttl = ttl_milliseconds(Some("999999999999999999999"));

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_ttl_underscore_returns_default() {
    // Act
    let ttl = ttl_milliseconds(Some("1_000"));

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_policy_default_ttl_is_2000() {
    // Act
    let ttl = BurstContextPolicy::default().ttl_milliseconds();

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_policy_from_env_value_parses() {
    // Act
    let ttl = BurstContextPolicy::from_env_value(Some("150")).ttl_milliseconds();

    // Assert
    assert_eq!(ttl, 150);
}

#[test]
fn test_burst_policy_from_env_value_missing_is_default() {
    // Act
    let ttl = BurstContextPolicy::from_env_value(None).ttl_milliseconds();

    // Assert
    assert_eq!(ttl, 2000);
}

#[test]
fn test_burst_decision_invalidates_only_mask_tags() {
    // Act / Assert
    assert!(!BurstDecision::Disabled.invalidates());
    assert!(!BurstDecision::NoContext.invalidates());
    assert!(BurstDecision::Expired.invalidates());
    assert!(!BurstDecision::VerifyAfter.invalidates());
    assert!(BurstDecision::KeyChanged.invalidates());
    assert!(BurstDecision::AnchorInvalidated.invalidates());
    assert!(BurstDecision::FrameChanged.invalidates());
    assert!(BurstDecision::WindowGone.invalidates());
    assert!(!BurstDecision::Reuse.invalidates());
}

#[test]
fn test_burst_decision_skips_only_skip_mask_tags() {
    // Act / Assert
    assert!(BurstDecision::Disabled.is_skipped());
    assert!(BurstDecision::NoContext.is_skipped());
    assert!(!BurstDecision::Expired.is_skipped());
    assert!(BurstDecision::VerifyAfter.is_skipped());
    assert!(!BurstDecision::KeyChanged.is_skipped());
    assert!(!BurstDecision::AnchorInvalidated.is_skipped());
    assert!(!BurstDecision::FrameChanged.is_skipped());
    assert!(!BurstDecision::WindowGone.is_skipped());
    assert!(!BurstDecision::Reuse.is_skipped());
}

#[test]
fn test_burst_decide_disabled_wins_over_verify_after_and_cache() {
    // Act
    let decision = decide(
        &BurstContextPolicy::new(-1),
        Some(&snapshot()),
        &key(),
        NOW,
        true,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Disabled);
}

#[test]
fn test_burst_decide_ttl_one_is_enabled_at_zero_elapsed() {
    // Act
    let decision = decide(
        &BurstContextPolicy::new(1),
        Some(&BurstContextSnapshot {
            refreshed_at: NOW,
            ..snapshot()
        }),
        &key(),
        NOW,
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Reuse);
}

#[test]
fn test_burst_decide_verify_after_short_circuits_valid_cache() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        true,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::VerifyAfter);
}

#[test]
fn test_burst_decide_missing_snapshot_returns_no_context() {
    // Act
    let decision = decide(&policy(), None, &key(), NOW, false, ANCHOR, live());

    // Assert
    assert_eq!(decision, BurstDecision::NoContext);
}

#[test]
fn test_burst_decide_empty_observation_context_returns_no_context() {
    // Arrange
    let cached = BurstContextSnapshot {
        observation_context: String::new(),
        ..snapshot()
    };

    // Act
    let decision = decide(
        &policy(),
        Some(&cached),
        &BurstContextKey {
            pid: 99,
            window_id: 99,
            observation_context: "other".to_owned(),
        },
        Duration::from_millis(9_000),
        false,
        ANCHOR + 1,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::NoContext);
}

#[test]
fn test_burst_decide_pid_mismatch_returns_key_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &BurstContextKey {
            pid: PID + 1,
            ..key()
        },
        NOW,
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::KeyChanged);
}

#[test]
fn test_burst_decide_window_mismatch_returns_key_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &BurstContextKey {
            window_id: WINDOW_ID + 1,
            ..key()
        },
        NOW,
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::KeyChanged);
}

#[test]
fn test_burst_decide_context_mismatch_returns_key_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &BurstContextKey {
            observation_context: "other".to_owned(),
            ..key()
        },
        NOW,
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::KeyChanged);
}

#[test]
fn test_burst_decide_elapsed_equal_to_ttl_returns_expired() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        Duration::from_millis(3_000),
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Expired);
}

#[test]
fn test_burst_decide_elapsed_below_ttl_reuses() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        Duration::from_millis(2_999),
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Reuse);
}

#[test]
fn test_burst_decide_clock_before_refreshed_is_not_expired() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        Duration::from_millis(999),
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Reuse);
}

#[test]
fn test_burst_decide_anchor_mismatch_returns_anchor_invalidated() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR + 1,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::AnchorInvalidated);
}

#[test]
fn test_burst_decide_live_frame_exact_epsilon_reuses() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds {
            x: 102.0,
            y: 202.0,
            width: 402.0,
            height: 302.0,
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Reuse);
}

#[test]
fn test_burst_decide_frame_x_beyond_epsilon_returns_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds { x: 102.5, ..FRAME }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::FrameChanged);
}

#[test]
fn test_burst_decide_frame_y_beyond_epsilon_returns_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds { y: 202.5, ..FRAME }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::FrameChanged);
}

#[test]
fn test_burst_decide_frame_width_beyond_epsilon_returns_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds {
            width: 402.5,
            ..FRAME
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::FrameChanged);
}

#[test]
fn test_burst_decide_frame_height_beyond_epsilon_returns_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds {
            height: 302.5,
            ..FRAME
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::FrameChanged);
}

#[test]
fn test_burst_decide_frame_nan_returns_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::Live(WindowBounds {
            width: f64::NAN,
            ..FRAME
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::FrameChanged);
}

#[test]
fn test_burst_decide_no_window_zero_rect_reuses() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        zero_no_window(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Reuse);
}

#[test]
fn test_burst_decide_no_window_x_nonzero_returns_window_gone() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::NoWindow(WindowBounds {
            x: 1.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::WindowGone);
}

#[test]
fn test_burst_decide_no_window_y_nonzero_returns_window_gone() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::NoWindow(WindowBounds {
            x: 0.0,
            y: 1.0,
            width: 0.0,
            height: 0.0,
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::WindowGone);
}

#[test]
fn test_burst_decide_no_window_width_nonzero_returns_window_gone() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::NoWindow(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 0.0,
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::WindowGone);
}

#[test]
fn test_burst_decide_no_window_height_nonzero_returns_window_gone() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR,
        FrameProbe::NoWindow(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 1.0,
        }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::WindowGone);
}

#[test]
fn test_burst_decide_key_changed_wins_over_expired() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &BurstContextKey {
            pid: PID + 1,
            ..key()
        },
        Duration::from_millis(9_000),
        false,
        ANCHOR + 1,
        FrameProbe::Live(WindowBounds { x: 500.0, ..FRAME }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::KeyChanged);
}

#[test]
fn test_burst_decide_expired_wins_over_anchor_invalidated() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        Duration::from_millis(3_000),
        false,
        ANCHOR + 1,
        FrameProbe::Live(WindowBounds { x: 500.0, ..FRAME }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Expired);
}

#[test]
fn test_burst_decide_anchor_invalidated_wins_over_frame_changed() {
    // Act
    let decision = decide(
        &policy(),
        Some(&snapshot()),
        &key(),
        NOW,
        false,
        ANCHOR + 1,
        FrameProbe::Live(WindowBounds { x: 500.0, ..FRAME }),
    );

    // Assert
    assert_eq!(decision, BurstDecision::AnchorInvalidated);
}

#[test]
fn test_burst_frame_matches_negative_delta_within_epsilon_returns_true() {
    // Arrange
    let shifted = WindowBounds {
        x: 98.0,
        y: 198.0,
        width: 398.0,
        height: 298.0,
    };

    // Act
    let matches = frame_matches(&FRAME, &shifted, FRAME_EPSILON);

    // Assert
    assert!(matches);
}

#[test]
fn test_burst_frame_matches_far_returns_false() {
    // Arrange
    let far = WindowBounds {
        x: 100.0,
        y: 200.0,
        width: 400.0,
        height: 303.0,
    };

    // Act
    let matches = frame_matches(&FRAME, &far, FRAME_EPSILON);

    // Assert
    assert!(!matches);
}

#[test]
fn test_burst_frame_matches_nan_returns_false() {
    // Arrange
    let nan = WindowBounds {
        x: f64::NAN,
        ..FRAME
    };

    // Act
    let matches = frame_matches(&FRAME, &nan, FRAME_EPSILON);

    // Assert
    assert!(!matches);
}

#[test]
fn test_burst_apply_decision_invalidating_clears_cache() {
    // Arrange
    let mut cache = Some(snapshot());

    // Act
    let reused = apply_decision(&mut cache, BurstDecision::Expired, NOW);

    // Assert
    assert_eq!(reused, None);
    assert_eq!(cache, None);
}

#[test]
fn test_burst_apply_decision_verify_after_leaves_cache_valid() {
    // Arrange
    let mut cache = Some(snapshot());

    // Act
    let reused = apply_decision(&mut cache, BurstDecision::VerifyAfter, NOW);

    // Assert
    assert_eq!(reused, None);
    assert_eq!(cache, Some(snapshot()));
}

#[test]
fn test_burst_apply_decision_disabled_leaves_cache_valid() {
    // Arrange
    let mut cache = Some(snapshot());

    // Act
    let reused = apply_decision(&mut cache, BurstDecision::Disabled, NOW);

    // Assert
    assert_eq!(reused, None);
    assert_eq!(cache, Some(snapshot()));
}

#[test]
fn test_burst_apply_decision_reuse_refreshes_refreshed_at() {
    // Arrange
    let mut cache = Some(snapshot());
    let refreshed = Duration::from_millis(2_500);

    // Act
    let reused = apply_decision(&mut cache, BurstDecision::Reuse, refreshed);

    // Assert
    assert_eq!(
        reused,
        Some(BurstContextSnapshot {
            refreshed_at: refreshed,
            ..snapshot()
        })
    );
    assert_eq!(cache, reused);
}

#[test]
fn test_burst_apply_decision_reuse_without_cache_returns_none() {
    // Arrange
    let mut cache = None;

    // Act
    let reused = apply_decision(&mut cache, BurstDecision::Reuse, NOW);

    // Assert
    assert_eq!(reused, None);
    assert_eq!(cache, None);
}

#[test]
fn test_burst_verify_after_returns_verify_after_for_valid_cache() {
    // Act
    let decision = verify_after(&policy(), Some(&snapshot()), &key(), NOW, ANCHOR, live());

    // Assert
    assert_eq!(decision, BurstDecision::VerifyAfter);
}

#[test]
fn test_burst_verify_after_disabled_policy_returns_disabled() {
    // Act
    let decision = verify_after(
        &BurstContextPolicy::new(0),
        Some(&snapshot()),
        &key(),
        NOW,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::Disabled);
}

#[test]
fn test_burst_verify_after_preserves_cache_for_reuse() {
    // Arrange
    let mut cache = Some(snapshot());

    // Act
    let decision = verify_after(&policy(), cache.as_ref(), &key(), NOW, ANCHOR, live());
    let reused = apply_decision(&mut cache, decision, NOW);
    let next = decide(
        &policy(),
        cache.as_ref(),
        &key(),
        NOW,
        false,
        ANCHOR,
        live(),
    );

    // Assert
    assert_eq!(decision, BurstDecision::VerifyAfter);
    assert_eq!(reused, None);
    assert_eq!(cache, Some(snapshot()));
    assert_eq!(next, BurstDecision::Reuse);
}

#[test]
fn test_burst_context_cache_insert_get_refresh_remove_and_debug() {
    // Arrange
    let cache = super::BurstContextCache::new();
    let snapshot = snapshot();
    let key = snapshot.key();

    // Act
    cache.insert(snapshot.clone());
    let present = cache.get(&key);
    let refreshed = cache.refresh(&key, NOW);
    let any = cache.any_snapshot();
    let debug = format!("{cache:?}");
    cache.remove(&key);
    let missing_after_remove = cache.get(&key);
    let missing_refresh = cache.refresh(&key, NOW);

    // Assert
    assert_eq!(present, Some(snapshot.clone()));
    assert_eq!(
        refreshed,
        Some(BurstContextSnapshot {
            refreshed_at: NOW,
            ..snapshot
        })
    );
    assert!(any.is_some());
    assert!(debug.contains("BurstContextCache"));
    assert_eq!(missing_after_remove, None);
    assert_eq!(missing_refresh, None);
    assert_eq!(cache.any_snapshot(), None);
}

fn poison<T: Send>(mutex: &Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_burst_context_cache_recovers_after_poisoned_lock() {
    // Arrange
    let cache = super::BurstContextCache::new();
    let snapshot = snapshot();
    let key = snapshot.key();
    poison(cache.inner.as_ref());

    // Act
    cache.insert(snapshot.clone());
    let present = cache.get(&key);

    // Assert
    assert_eq!(present, Some(snapshot));
}
