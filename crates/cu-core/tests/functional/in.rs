// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the input plane's click routing and verification contracts (RE4 RT37).
//!
//! The delivery timing row `in04_click_delivery_timing` is fixture-gated by
//! `fixtures/kimicu-0.7.10/input/click-delivery.json` (U-29) and lives in the
//! integration suite (`crates/cu-core/tests/integration/in.rs`).

use cu_core::input::click::{
    ClickAnchor, ClickChannel, ClickDelivery, ClickRouteHost, ClickRouteRequest,
    ERROR_INVALID_CHANNEL, route,
};
use cu_core::input::verify::{EFFECT_UNVERIFIABLE, should_retry, unverifiable};
use cu_core::result::OkResult;
use mockall::Sequence;
use mockall::predicate::eq;
use serde_json::json;

const TARGET_PID: i32 = 4242;

mod route_host {
    use super::{
        ClickAnchor, ClickChannel, ClickDelivery, ClickRouteHost, ClickRouteRequest, OkResult,
    };
    use cu_core::input::click::BurstActionContext;

    use cu_core::input::click::ClickControl;

    mockall::mock! {
        pub Host {}
        impl ClickRouteHost for Host {
            fn release_public_click(&self, pid: i32);
            fn menu_command(&self, pid: i32, request: &ClickRouteRequest)
                -> Option<OkResult>;
            fn release_context_menu(&self);
            fn drop_cached_ax_element(&self, pid: i32);
            fn indexed_ax_press(&self, pid: i32, request: &ClickRouteRequest)
                -> Option<OkResult>;
            fn anchor(&self, pid: i32) -> Option<ClickAnchor>;
            fn burst_validate(
                &self,
                pid: i32,
                window_id: Option<u32>,
                verify_after: bool,
            ) -> Option<BurstActionContext>;
            fn deliver(
                &self,
                pid: i32,
                request: &ClickRouteRequest,
                burst: Option<BurstActionContext>,
            ) -> ClickDelivery;
            fn current_window_title(&self, pid: i32, window_id: u32) -> Option<String>;
            fn click_with_explicit_channel<'a>(
                &self,
                pid: i32,
                channel: ClickChannel,
                request: &ClickRouteRequest,
                control: Option<&'a ClickControl<'a>>,
            ) -> OkResult;
        }
    }
}

use route_host::MockHost;

#[test]
fn in03_click_routing_order() {
    // Arrange: invalid channel has no host effect and the 41-byte message is exact.
    let mut invalid_host = MockHost::new();
    invalid_host.expect_release_public_click().times(0);
    invalid_host.expect_menu_command().times(0);
    invalid_host.expect_release_context_menu().times(0);
    invalid_host.expect_drop_cached_ax_element().times(0);
    invalid_host.expect_indexed_ax_press().times(0);
    invalid_host.expect_anchor().times(0);
    invalid_host.expect_burst_validate().times(0);
    invalid_host.expect_deliver().times(0);
    invalid_host.expect_current_window_title().times(0);
    invalid_host.expect_click_with_explicit_channel().times(0);
    let invalid = ClickRouteRequest {
        channel: Some("bogus".to_owned()),
        ..ClickRouteRequest::default()
    };

    // Act
    let invalid_result = route(TARGET_PID, &invalid, &invalid_host);

    // Assert
    assert_eq!(ERROR_INVALID_CHANNEL.len(), 41);
    assert_eq!(
        ERROR_INVALID_CHANNEL,
        "channel must be auto, skylight, or public"
    );
    assert!(!invalid_result.ok);
    assert_eq!(
        invalid_result.message.as_deref(),
        Some("channel must be auto, skylight, or public")
    );
    assert_eq!(invalid_result.error, None);

    // Arrange: the full auto order with diagnostics and title drift.
    let mut sequence = Sequence::new();
    let request = ClickRouteRequest {
        channel: Some("auto".to_owned()),
        verify_after: true,
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };
    let anchor = ClickAnchor {
        window_id: 7,
        title: "Old title".to_owned(),
    };
    let burst = cu_core::input::click::BurstActionContext { window_id: Some(7) };
    let expected_burst = burst.clone();
    let mut auto_host = MockHost::new();
    auto_host
        .expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    auto_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    auto_host
        .expect_release_context_menu()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| ());
    auto_host
        .expect_drop_cached_ax_element()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    auto_host
        .expect_indexed_ax_press()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    auto_host
        .expect_anchor()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(move |_| Some(anchor.clone()));
    auto_host
        .expect_burst_validate()
        .with(eq(TARGET_PID), eq(Some(7)), eq(true))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(move |_, _, _| Some(expected_burst.clone()));
    auto_host
        .expect_deliver()
        .with(eq(TARGET_PID), eq(request.clone()), eq(Some(burst)))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _, _| ClickDelivery {
            result: unverifiable(),
            diagnostic: Some("pending diagnostic".to_owned()),
        });
    auto_host
        .expect_current_window_title()
        .with(eq(TARGET_PID), eq(7))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Some("New title".to_owned()));

    // Act
    let auto_result = route(TARGET_PID, &request, &auto_host);

    // Assert
    assert!(auto_result.ok);
    assert_eq!(auto_result.verified, Some(false));
    assert_eq!(auto_result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        auto_result.message.as_deref(),
        Some(
            "pending diagnostic | window title changed since the anchor screenshot: \"Old title\" — \"New title\" — the page may have changed; re-observe before trusting coordinates"
        )
    );

    // Arrange: menu short-circuit returns its result and stops the route.
    let menu_request = ClickRouteRequest::default();
    let mut menu_host = MockHost::new();
    menu_host
        .expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    menu_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq(menu_request.clone()))
        .times(1)
        .returning(|_, _| {
            let mut result = unverifiable();
            result.message = Some("menu handled".to_owned());
            Some(result)
        });
    menu_host.expect_release_context_menu().times(0);
    menu_host.expect_drop_cached_ax_element().times(0);
    menu_host.expect_indexed_ax_press().times(0);
    menu_host.expect_anchor().times(0);
    menu_host.expect_burst_validate().times(0);
    menu_host.expect_deliver().times(0);

    // Act
    let menu_result = route(TARGET_PID, &menu_request, &menu_host);

    // Assert
    assert_eq!(menu_result.message.as_deref(), Some("menu handled"));

    // Arrange: an explicit channel bypasses every automatic stage.
    let explicit = ClickRouteRequest {
        channel: Some("public".to_owned()),
        ..ClickRouteRequest::default()
    };
    let mut explicit_host = MockHost::new();
    explicit_host.expect_release_public_click().times(0);
    explicit_host.expect_menu_command().times(0);
    explicit_host
        .expect_release_context_menu()
        .times(1)
        .returning(|| ());
    explicit_host.expect_drop_cached_ax_element().times(0);
    explicit_host.expect_indexed_ax_press().times(0);
    explicit_host.expect_anchor().times(0);
    explicit_host.expect_burst_validate().times(0);
    explicit_host.expect_deliver().times(0);
    explicit_host
        .expect_click_with_explicit_channel()
        .with(
            eq(TARGET_PID),
            eq(ClickChannel::Public),
            eq(explicit.clone()),
            mockall::predicate::always(),
        )
        .times(1)
        .returning(|_, _, _, _| unverifiable());

    // Act
    let explicit_result = route(TARGET_PID, &explicit, &explicit_host);

    // Assert
    assert_eq!(explicit_result, unverifiable());
}

#[test]
fn in24_no_auto_repeat() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the shared unverifiable outcome.
    let outcome = unverifiable();

    // Act
    let outcome_value = serde_json::to_value(&outcome)?;

    // Assert
    assert!(outcome.ok);
    assert_eq!(outcome.verified, Some(false));
    assert_eq!(outcome.effect.as_deref(), Some(EFFECT_UNVERIFIABLE));
    assert_eq!(outcome.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(
        outcome_value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
        })
    );
    assert!(!should_retry(&outcome));

    // Arrange: a delivered click with an unobserved effect is delivered once.
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };
    let mut host = MockHost::new();
    host.expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_indexed_ax_press()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_anchor()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_burst_validate()
        .with(eq(TARGET_PID), eq(None), eq(false))
        .times(1)
        .returning(|_, _, _| None);
    host.expect_deliver()
        .with(eq(TARGET_PID), eq(request.clone()), eq(None))
        .times(1)
        .returning(|_, _, _| ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        });

    // Act
    let routed = route(TARGET_PID, &request, &host);

    // Assert
    assert!(routed.ok);
    assert_eq!(routed.verified, Some(false));
    assert_eq!(routed.effect.as_deref(), Some("unverifiable"));
    assert_eq!(routed.verification_required.as_deref(), Some("screenshot"));
    assert!(!should_retry(&routed));
    Ok(())
}
