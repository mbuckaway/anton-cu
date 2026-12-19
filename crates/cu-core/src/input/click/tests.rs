// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for click channel validation, routing order and diagnostics.

use std::cell::RefCell;
use std::time::Duration;

use mockall::Sequence;
use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::input::verify::unverifiable;
use crate::input::{Cancellation, StopReason};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::click::{Args, Button, Channel};

use super::{
    BurstActionContext, ClickAnchor, ClickChannel, ClickControl, ClickDelivery, ClickLoopStop,
    ClickPoint, ClickRouteRequest, ClickSnapshot, ClickSnapshotNode, ClickStep,
    DIAGNOSTIC_SEPARATOR, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_DEGENERATE_FRAME,
    ERROR_DISABLED_TARGET, ERROR_INVALID_CHANNEL, ERROR_MENU_CLICK_SHAPE, ERROR_MODAL_GUARD,
    ERROR_NO_CACHED_SNAPSHOT, ERROR_NO_CAPTURED_HANDLE, ERROR_POSTCONDITION_NOT_OBSERVED,
    FRAME_STRIP_HANDSHAKE_ENV, MESSAGE_AX_PRESS_DELIVERED, MESSAGE_UNVERIFIED,
    MESSAGE_USER_INTERVENED, MockClickAuxHost, MockClickRouteHost, ModalIndexedActionRoute,
    TITLE_DRIFT_PREFIX, TITLE_DRIFT_SEPARATOR, TITLE_DRIFT_SUFFIX, USED_BACKEND_AX_PRESS,
    USED_BACKEND_BACKGROUND_TARGETED, USED_BACKEND_MODAL_GUARD,
    VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, annotate_user_intervention, channel_error_result,
    click_indexed_semantic_ax_press, click_menu_command_if_needed, click_steps,
    deliver_click_states, indexed_static_text_ax_press_ancestor, join_diagnostics,
    modal_indexed_action_route, observable_ax_state_signature, parse_channel,
    recording_verification, route, route_with_control, should_reject_degenerate_frame,
    should_use_indexed_button_ax_press, snapshot_context_menu_root, snapshot_index_error,
    snapshot_index_is_menu_bar_target, title_drift_warning, unconfirmed_delivery,
};

const TARGET_PID: i32 = 77;

fn marked_result(marker: &str) -> OkResult {
    let mut result = unverifiable();
    result.message = Some(marker.to_owned());
    result
}

fn auto_route_host(
    request: &ClickRouteRequest,
    anchor: Option<ClickAnchor>,
    delivery: ClickDelivery,
) -> MockClickRouteHost {
    let window_id = anchor.as_ref().map(|anchor| anchor.window_id);
    let verify_after = request.verify_after;
    let mut host = MockClickRouteHost::new();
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
        .returning(move |_| anchor.clone());
    host.expect_burst_validate()
        .with(eq(TARGET_PID), eq(window_id), eq(verify_after))
        .times(1)
        .returning(|_, _, _| None);
    host.expect_deliver()
        .with(eq(TARGET_PID), eq(request.clone()), eq(None))
        .times(1)
        .returning(move |_, _, _| delivery.clone());
    host
}

#[test]
fn test_click_parse_channel_accepts_allowed_values() {
    // Arrange / Act / Assert
    assert_eq!(parse_channel(None), Ok(ClickChannel::Auto));
    assert_eq!(parse_channel(Some("")), Ok(ClickChannel::Auto));
    assert_eq!(parse_channel(Some("auto")), Ok(ClickChannel::Auto));
    assert_eq!(parse_channel(Some("skylight")), Ok(ClickChannel::Skylight));
    assert_eq!(parse_channel(Some("public")), Ok(ClickChannel::Public));
}

#[test]
fn test_click_parse_channel_rejects_unknown_value() {
    // Arrange
    let value = Some("Public");

    // Act
    let parsed = parse_channel(value);

    // Assert
    assert_eq!(parsed, Err(super::ChannelError));
}

#[test]
fn test_click_channel_error_result_is_41_bytes() {
    // Arrange / Act
    let result = channel_error_result();

    // Assert
    assert_eq!(ERROR_INVALID_CHANNEL.len(), 41);
    assert_eq!(
        ERROR_INVALID_CHANNEL,
        "channel must be auto, skylight, or public"
    );
    assert!(!result.ok);
    assert_eq!(result.message.as_deref(), Some(ERROR_INVALID_CHANNEL));
    assert_eq!(result.error, None);
    assert_eq!(result.error_code, None);
    assert_eq!(result.verified, None);
    assert_eq!(result.effect, None);
}

#[test]
fn test_click_request_from_args_maps_channel_and_button_alias() {
    // Arrange
    let args = Args {
        button: Some(Button::Right),
        channel: Some(Channel::Public),
        count: Some(2),
        hold_ms: 120,
        hover_ms: Some(15),
        mouse_button: Some(Button::Middle),
        pid: Some(TARGET_PID),
        verify_after: Some(true),
        window_id: Some(1064),
        x: Some(3.5),
        y: Some(4.5),
        ..Args::default()
    };

    // Act
    let request = ClickRouteRequest::from_args(&args);

    // Assert
    assert_eq!(request.channel.as_deref(), Some("public"));
    assert!(request.verify_after);
    assert!(!request.web_text_focus);
    assert_eq!(request.x, Some(3.5));
    assert_eq!(request.y, Some(4.5));
    assert_eq!(request.window_id, Some(1064));
    assert_eq!(request.count, 2);
    assert_eq!(request.button, Button::Middle);
    assert_eq!(request.hold_ms, 120);
    assert_eq!(request.hover_ms, Some(15));
}

#[test]
fn test_click_request_from_args_maps_remaining_channels_and_defaults() {
    // Arrange
    let auto = Args {
        channel: Some(Channel::Auto),
        button: Some(Button::Right),
        verify_after: Some(false),
        ..Args::default()
    };
    let skylight = Args {
        channel: Some(Channel::Skylight),
        ..Args::default()
    };
    let empty = Args::default();

    // Act
    let auto_request = ClickRouteRequest::from_args(&auto);
    let skylight_request = ClickRouteRequest::from_args(&skylight);
    let empty_request = ClickRouteRequest::from_args(&empty);

    // Assert
    assert_eq!(auto_request.channel.as_deref(), Some("auto"));
    assert!(!auto_request.verify_after);
    assert_eq!(auto_request.button, Button::Right);
    assert_eq!(auto_request.count, 1);
    assert_eq!(auto_request.hold_ms, 40);
    assert_eq!(skylight_request.channel.as_deref(), Some("skylight"));
    assert_eq!(skylight_request.button, Button::Left);
    assert_eq!(empty_request.channel, None);
    assert_eq!(empty_request.button, Button::Left);
    assert_eq!(empty_request.window_id, None);
}

#[test]
fn test_click_route_invalid_channel_returns_before_host_stages() {
    // Arrange
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click().times(0);
    host.expect_menu_command().times(0);
    host.expect_release_context_menu().times(0);
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);
    host.expect_current_window_title().times(0);
    host.expect_click_with_explicit_channel().times(0);
    let request = ClickRouteRequest {
        channel: Some("unknown".to_owned()),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, channel_error_result());
}

#[test]
fn test_click_route_explicit_public_skips_auto_stages() {
    // Arrange
    let request = ClickRouteRequest {
        channel: Some("public".to_owned()),
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click().times(0);
    host.expect_menu_command().times(0);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);
    host.expect_click_with_explicit_channel()
        .with(
            eq(TARGET_PID),
            eq(ClickChannel::Public),
            eq(request.clone()),
            mockall::predicate::always(),
        )
        .times(1)
        .returning(|_, _, _, _| marked_result("explicit"));

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.message.as_deref(), Some("explicit"));
}

#[test]
fn test_click_route_explicit_skylight_skips_auto_stages() {
    // Arrange
    let request = ClickRouteRequest {
        channel: Some("skylight".to_owned()),
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click().times(0);
    host.expect_menu_command().times(0);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);
    host.expect_click_with_explicit_channel()
        .with(
            eq(TARGET_PID),
            eq(ClickChannel::Skylight),
            eq(request.clone()),
            mockall::predicate::always(),
        )
        .times(1)
        .returning(|_, _, _, _| marked_result("skylight"));

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.message.as_deref(), Some("skylight"));
}

#[test]
fn test_click_route_menu_command_short_circuits() {
    // Arrange
    let request = ClickRouteRequest::default();
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| Some(marked_result("menu")));
    host.expect_release_context_menu().times(0);
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.message.as_deref(), Some("menu"));
}

#[test]
fn test_click_route_indexed_ax_press_short_circuits_when_not_web_text_focus() {
    // Arrange
    let request = ClickRouteRequest::default();
    let mut host = MockClickRouteHost::new();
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
        .returning(|_, _| Some(marked_result("indexed")));
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.message.as_deref(), Some("indexed"));
}

#[test]
fn test_click_route_web_text_focus_skips_indexed_ax_press() {
    // Arrange
    let request = ClickRouteRequest {
        web_text_focus: true,
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickRouteHost::new();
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
    host.expect_indexed_ax_press().times(0);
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
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_click_route_joins_diagnostics_pending_first_and_appends_title_drift() {
    // Arrange
    let request = ClickRouteRequest {
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let anchor = ClickAnchor {
        window_id: 9,
        title: "Old".to_owned(),
    };
    let mut host = auto_route_host(
        &request,
        Some(anchor),
        ClickDelivery {
            result: marked_result("existing warning"),
            diagnostic: Some("pending".to_owned()),
        },
    );
    host.expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| Some("New".to_owned()));

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    let warning = title_drift_warning("Old", "New");
    assert_eq!(
        result.message.as_deref(),
        Some(format!("pending | existing warning | {warning}").as_str())
    );
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_click_route_title_drift_does_not_change_ok() {
    // Arrange
    let request = ClickRouteRequest::default();
    let anchor = ClickAnchor {
        window_id: 9,
        title: "Old".to_owned(),
    };
    let mut host = auto_route_host(
        &request,
        Some(anchor),
        ClickDelivery {
            result: marked_result("ok delivery"),
            diagnostic: None,
        },
    );
    host.expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| Some("New".to_owned()));

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert!(result.ok);
    assert_eq!(
        result.message.as_deref(),
        Some(format!("ok delivery | {}", title_drift_warning("Old", "New")).as_str())
    );
}

#[test]
fn test_click_route_equal_title_produces_no_drift_warning() {
    // Arrange
    let request = ClickRouteRequest::default();
    let anchor = ClickAnchor {
        window_id: 9,
        title: "Same".to_owned(),
    };
    let mut host = auto_route_host(
        &request,
        Some(anchor),
        ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        },
    );
    host.expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| Some("Same".to_owned()));

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.message, None);
}

#[test]
fn test_click_route_empty_or_missing_titles_produce_no_warning() {
    // Arrange
    let request = ClickRouteRequest::default();
    let empty_anchor = ClickAnchor {
        window_id: 9,
        title: String::new(),
    };
    let mut empty_anchor_host = auto_route_host(
        &request,
        Some(empty_anchor),
        ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        },
    );
    empty_anchor_host
        .expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| Some("New".to_owned()));
    let old_anchor = ClickAnchor {
        window_id: 9,
        title: "Old".to_owned(),
    };
    let mut empty_current_host = auto_route_host(
        &request,
        Some(old_anchor),
        ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        },
    );
    empty_current_host
        .expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| Some(String::new()));
    let missing_anchor = ClickAnchor {
        window_id: 9,
        title: "Old".to_owned(),
    };
    let mut missing_current_host = auto_route_host(
        &request,
        Some(missing_anchor),
        ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        },
    );
    missing_current_host
        .expect_current_window_title()
        .with(eq(TARGET_PID), eq(9))
        .times(1)
        .returning(|_, _| None);

    // Act
    let empty_anchor_result = route(TARGET_PID, &request, &empty_anchor_host);
    let empty_current_result = route(TARGET_PID, &request, &empty_current_host);
    let missing_current_result = route(TARGET_PID, &request, &missing_current_host);

    // Assert
    assert_eq!(empty_anchor_result.message, None);
    assert_eq!(empty_current_result.message, None);
    assert_eq!(missing_current_result.message, None);
}

#[test]
fn test_click_route_without_anchor_keeps_delivery_message_and_normalizes_unverified() {
    // Arrange
    let request = ClickRouteRequest {
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let mut result = unverifiable();
    result.verified = Some(false);
    result.effect = None;
    result.verification_required = None;
    result.message = Some("delivered".to_owned());
    let mut host = MockClickRouteHost::new();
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
        .with(eq(TARGET_PID), eq(None), eq(true))
        .times(1)
        .returning(|_, _, _| Some(BurstActionContext { window_id: None }));
    host.expect_deliver()
        .with(
            eq(TARGET_PID),
            eq(request.clone()),
            eq(Some(BurstActionContext { window_id: None })),
        )
        .times(1)
        .returning(move |_, _, _| ClickDelivery {
            result: result.clone(),
            diagnostic: Some(String::new()),
        });
    host.expect_current_window_title().times(0);

    // Act
    let routed = route(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(routed.message.as_deref(), Some("delivered"));
    assert_eq!(routed.effect.as_deref(), Some("unverifiable"));
    assert_eq!(routed.verification_required.as_deref(), Some("screenshot"));
}

#[test]
fn test_click_join_diagnostics_filters_empty_and_joins_with_pipe() {
    // Arrange
    let parts = vec!["first".to_owned(), String::new(), "second".to_owned()];
    let empty: Vec<String> = vec![String::new(), String::new()];

    // Act
    let joined = join_diagnostics(&parts);
    let joined_empty = join_diagnostics(&empty);

    // Assert
    assert_eq!(DIAGNOSTIC_SEPARATOR, " | ");
    assert_eq!(joined.as_deref(), Some("first | second"));
    assert_eq!(joined_empty, None);
}

#[test]
fn test_click_title_drift_warning_is_byte_exact() {
    // Arrange / Act
    let warning = title_drift_warning("Old", "New");

    // Assert
    assert_eq!(
        TITLE_DRIFT_PREFIX,
        "window title changed since the anchor screenshot: \""
    );
    assert_eq!(TITLE_DRIFT_PREFIX.len(), 51);
    assert_eq!(TITLE_DRIFT_SEPARATOR, "\" — \"");
    assert_eq!(TITLE_DRIFT_SEPARATOR.len(), 7);
    assert_eq!(TITLE_DRIFT_SUFFIX.len(), 71);
    assert_eq!(
        warning,
        "window title changed since the anchor screenshot: \"Old\" — \"New\" — the page may have changed; re-observe before trusting coordinates"
    );
    assert_eq!(
        TITLE_DRIFT_SUFFIX,
        "\" — the page may have changed; re-observe before trusting coordinates"
    );
}

#[test]
fn test_click_unconfirmed_delivery_matches_fixture_fields() {
    // Arrange / Act
    let result = unconfirmed_delivery(Some(1064));

    // Assert
    assert_eq!(
        VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
        "accessibility_or_screenshot"
    );
    assert_eq!(USED_BACKEND_BACKGROUND_TARGETED, "background_targeted");
    assert_eq!(
        MESSAGE_UNVERIFIED,
        "mouse sequence posted; effect is unverified; re-observe before deciding whether another click is needed; no automatic retry"
    );
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_UNVERIFIED));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.window_id, Some(1064));
    assert_eq!(result.error, None);
    assert_eq!(result.error_code, None);
}

#[test]
fn test_click_unconfirmed_delivery_omits_absent_window() {
    // Arrange / Act
    let result = unconfirmed_delivery(None);

    // Assert
    assert!(result.ok);
    assert_eq!(result.window_id, None);
    assert_eq!(result.verified, Some(false));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
}

#[test]
fn test_click_click_steps_single_click_without_delays() {
    // Arrange / Act
    let steps = click_steps(1, 0, None);

    // Assert
    assert_eq!(
        steps,
        vec![
            ClickStep {
                click_state: 1,
                mouse_down: true,
                delay_before: None,
            },
            ClickStep {
                click_state: 1,
                mouse_down: false,
                delay_before: None,
            },
        ]
    );
}

#[test]
fn test_click_click_steps_multi_click_applies_hover_then_hold() {
    // Arrange / Act
    let steps = click_steps(2, 40, Some(15));

    // Assert
    assert_eq!(
        steps,
        vec![
            ClickStep {
                click_state: 1,
                mouse_down: true,
                delay_before: Some(Duration::from_millis(15)),
            },
            ClickStep {
                click_state: 1,
                mouse_down: false,
                delay_before: None,
            },
            ClickStep {
                click_state: 2,
                mouse_down: true,
                delay_before: Some(Duration::from_millis(40)),
            },
            ClickStep {
                click_state: 2,
                mouse_down: false,
                delay_before: None,
            },
        ]
    );
}

#[test]
fn test_click_click_steps_three_clicks_hold_on_each_later_down() {
    // Arrange / Act
    let steps = click_steps(3, 80, Some(30));

    // Assert
    assert_eq!(steps.len(), 6);
    assert_eq!(
        steps
            .iter()
            .map(|step| (step.click_state, step.mouse_down, step.delay_before))
            .collect::<Vec<_>>(),
        vec![
            (1, true, Some(Duration::from_millis(30))),
            (1, false, None),
            (2, true, Some(Duration::from_millis(80))),
            (2, false, None),
            (3, true, Some(Duration::from_millis(80))),
            (3, false, None),
        ]
    );
}

#[test]
fn test_click_click_steps_clamps_zero_count_to_one() {
    // Arrange / Act
    let steps = click_steps(0, 40, Some(15));

    // Assert
    assert_eq!(
        steps,
        vec![
            ClickStep {
                click_state: 1,
                mouse_down: true,
                delay_before: Some(Duration::from_millis(15)),
            },
            ClickStep {
                click_state: 1,
                mouse_down: false,
                delay_before: None,
            },
        ]
    );
}

#[test]
fn test_click_click_steps_ignores_non_positive_delays() {
    // Arrange / Act
    let zero = click_steps(2, 0, Some(0));
    let negative = click_steps(2, -5, Some(-1));

    // Assert
    assert_eq!(
        zero,
        vec![
            ClickStep {
                click_state: 1,
                mouse_down: true,
                delay_before: None,
            },
            ClickStep {
                click_state: 1,
                mouse_down: false,
                delay_before: None,
            },
            ClickStep {
                click_state: 2,
                mouse_down: true,
                delay_before: None,
            },
            ClickStep {
                click_state: 2,
                mouse_down: false,
                delay_before: None,
            },
        ]
    );
    assert!(negative.iter().all(|step| step.delay_before.is_none()));
}

fn base_request() -> ClickRouteRequest {
    ClickRouteRequest {
        index: Some(0),
        ..ClickRouteRequest::default()
    }
}

fn click_node(depth: usize, role: &str) -> ClickSnapshotNode {
    ClickSnapshotNode {
        depth,
        role: role.to_owned(),
        actions: Vec::new(),
        enabled: Some(true),
        position: Some([10.0, 20.0]),
        size: Some([30.0, 40.0]),
        handle: Some(7),
    }
}

fn press_node(depth: usize, role: &str, handle: u64) -> ClickSnapshotNode {
    let mut value = click_node(depth, role);
    value.actions = vec!["AXPress".to_owned()];
    value.handle = Some(handle);
    value
}

fn click_snapshot(nodes: Vec<ClickSnapshotNode>) -> ClickSnapshot {
    ClickSnapshot {
        active_modal: false,
        nodes,
    }
}

fn host_failure() -> OkResult {
    crate::error::ToolFailure::preflight("gate refused").into_result()
}

fn expect_indexed_common(
    host: &mut MockClickAuxHost,
    snapshot: &ClickSnapshot,
    request: &ClickRouteRequest,
) {
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot.clone());
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
}

fn expect_delivery_tail(host: &mut MockClickAuxHost) {
    host.expect_env_value()
        .with(eq(FRAME_STRIP_HANDSHAKE_ENV))
        .times(1)
        .returning(|_| None);
    host.expect_cursor_position().times(2).returning(|| None);
}

#[test]
fn test_click_request_from_args_maps_index_screenshot_and_hold_presence_default() {
    // Arrange
    let args = Args {
        index: Some(4),
        screenshot_id: Some("shot-1".to_owned()),
        ..Args::default()
    };

    // Act
    let request = ClickRouteRequest::from_args(&args);

    // Assert
    assert_eq!(request.index, Some(4));
    assert_eq!(request.screenshot_id.as_deref(), Some("shot-1"));
    assert!(!request.hold_ms_present);
}

#[test]
fn test_click_snapshot_index_error_none_snapshot_returns_no_cached_text() {
    // Arrange / Act
    let error = snapshot_index_error(None, 0);

    // Assert
    assert_eq!(error.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
    assert_eq!(ERROR_NO_CACHED_SNAPSHOT.len(), 47);
    assert_eq!(
        ERROR_NO_CACHED_SNAPSHOT,
        "no cached snapshot \u{2014} call get_app_state first"
    );
}

#[test]
fn test_click_snapshot_index_error_in_range_returns_none() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXButton")]);

    // Act
    let error = snapshot_index_error(Some(&snapshot), 0);

    // Assert
    assert_eq!(error, None);
}

#[test]
fn test_click_snapshot_index_error_out_of_range_uses_existing_refusal() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXButton")]);

    // Act
    let negative = snapshot_index_error(Some(&snapshot), -1);
    let high = snapshot_index_error(Some(&snapshot), 1);

    // Assert
    assert_eq!(
        negative.as_deref(),
        Some("index -1 is out of range for 1 saved nodes")
    );
    assert_eq!(
        high.as_deref(),
        Some("index 1 is out of range for 1 saved nodes")
    );
}

#[test]
fn test_click_menu_bar_target_true_for_item_under_menu_bar() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXMenuBar"),
        click_node(1, "AXMenuBarItem"),
    ]);

    // Act
    let hit = snapshot_index_is_menu_bar_target(&snapshot, 1);
    let bar = snapshot_index_is_menu_bar_target(&snapshot, 0);

    // Assert
    assert!(hit);
    assert!(!bar);
}

#[test]
fn test_click_menu_bar_target_true_for_strict_subtree_prefix() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXMenuBar"),
        click_node(1, "AXMenuItem"),
        click_node(2, "AXMenu"),
    ]);

    // Act
    let item = snapshot_index_is_menu_bar_target(&snapshot, 1);
    let nested = snapshot_index_is_menu_bar_target(&snapshot, 2);

    // Assert
    assert!(item);
    assert!(nested);
}

#[test]
fn test_click_menu_bar_target_false_for_out_of_range_and_unrelated() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXMenuBarItem")]);

    // Act
    let negative = snapshot_index_is_menu_bar_target(&snapshot, -1);
    let high = snapshot_index_is_menu_bar_target(&snapshot, 9);
    let standalone = snapshot_index_is_menu_bar_target(&snapshot, 0);

    // Assert
    assert!(!negative);
    assert!(!high);
    assert!(!standalone);
}

#[test]
fn test_click_context_menu_root_returns_deepest_menu_ancestor() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXWindow"),
        click_node(1, "AXMenu"),
        click_node(2, "AXMenu"),
        click_node(3, "AXMenuItem"),
    ]);

    // Act
    let root = snapshot_context_menu_root(&snapshot, 3);

    // Assert
    assert_eq!(root, Some(2));
}

#[test]
fn test_click_context_menu_root_nil_for_non_menu_or_out_of_range() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXButton")]);

    // Act
    let non_menu = snapshot_context_menu_root(&snapshot, 0);
    let out_of_range = snapshot_context_menu_root(&snapshot, 3);

    // Assert
    assert_eq!(non_menu, None);
    assert_eq!(out_of_range, None);
}

#[test]
fn test_click_context_menu_root_nil_for_menu_bar_target() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXMenuBar"),
        click_node(1, "AXMenuItem"),
    ]);

    // Act
    let root = snapshot_context_menu_root(&snapshot, 1);

    // Assert
    assert_eq!(root, None);
}

#[test]
fn test_click_menu_command_if_needed_without_index_returns_none() {
    // Arrange
    let host = MockClickAuxHost::new();
    let request = ClickRouteRequest::default();

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_menu_command_if_needed_without_snapshot_returns_none() {
    // Arrange
    let request = base_request();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_menu_command_if_needed_non_menu_target_returns_none() {
    // Arrange
    let request = base_request();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![click_node(0, "AXButton")]));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_menu_command_if_needed_count_two_returns_shape_refusal() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        count: 2,
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.message, value.effect)),
        Some((false, Some(ERROR_MENU_CLICK_SHAPE.to_owned()), None, None))
    );
    assert_eq!(ERROR_MENU_CLICK_SHAPE.len(), 99);
}

#[test]
fn test_click_menu_command_if_needed_right_button_returns_shape_refusal() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        button: Button::Right,
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_MENU_CLICK_SHAPE.to_owned())
    );
}

#[test]
fn test_click_menu_command_if_needed_hover_returns_shape_refusal() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        hover_ms: Some(5),
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_MENU_CLICK_SHAPE.to_owned())
    );
}

#[test]
fn test_click_menu_command_if_needed_hold_present_returns_shape_refusal() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        hold_ms_present: true,
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_MENU_CLICK_SHAPE.to_owned())
    );
}

#[test]
fn test_click_menu_command_if_needed_gate_failure_returns_it() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };
    let failure = host_failure();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_prepare_action_window().times(0);
    host.expect_perform_semantic_menu_action().times(0);

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, Some(failure));
}

#[test]
fn test_click_menu_command_if_needed_prepare_failure_returns_it() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };
    let failure = host_failure();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_perform_semantic_menu_action().times(0);

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, Some(failure));
}

#[test]
fn test_click_menu_command_if_needed_performs_semantic_ax_press() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        window_id: Some(7),
        ..ClickRouteRequest::default()
    };
    let semantic = marked_result("semantic menu");
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_perform_semantic_menu_action()
        .with(eq(TARGET_PID), eq(1), eq("AXPress"), eq(Some(7)))
        .times(1)
        .return_const(Some(semantic.clone()));

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, Some(semantic));
}

#[test]
fn test_click_menu_command_if_needed_missing_semantic_host_returns_unavailable() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(click_snapshot(vec![
            click_node(0, "AXMenuBar"),
            click_node(1, "AXMenuBarItem"),
        ]));
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_perform_semantic_menu_action()
        .with(eq(TARGET_PID), eq(1), eq("AXPress"), eq(None))
        .times(1)
        .returning(|_, _, _, _| None);

    // Act
    let result = click_menu_command_if_needed(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error)),
        Some((false, Some("platform service unavailable".to_owned())))
    );
}

#[test]
fn test_click_indexed_press_x_guard_returns_none() {
    // Arrange
    let host = MockClickAuxHost::new();
    let request = ClickRouteRequest {
        index: Some(0),
        x: Some(1.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_y_guard_returns_none() {
    // Arrange
    let host = MockClickAuxHost::new();
    let request = ClickRouteRequest {
        index: Some(0),
        y: Some(2.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_index_guard_returns_none() {
    // Arrange
    let host = MockClickAuxHost::new();
    let request = ClickRouteRequest::default();

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_snapshot_index_error_returns_failure() {
    // Arrange
    let request = base_request();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .return_const(Some("snapshot index message".to_owned()));
    host.expect_snapshot().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.used_backend)),
        Some((false, Some("snapshot index message".to_owned()), None))
    );
}

#[test]
fn test_click_indexed_press_missing_snapshot_returns_none() {
    // Arrange
    let request = base_request();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_modal_guard_refusal_uses_modal_backend() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(0),
        button: Button::Right,
        ..ClickRouteRequest::default()
    };
    let mut snapshot = click_snapshot(vec![press_node(0, "AXButton", 7)]);
    snapshot.active_modal = true;
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.used_backend)),
        Some((
            false,
            Some(ERROR_MODAL_GUARD.to_owned()),
            Some(USED_BACKEND_MODAL_GUARD.to_owned())
        ))
    );
}

#[test]
fn test_click_indexed_press_static_text_ancestor_delivers_on_button() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![
        press_node(0, "AXButton", 42),
        click_node(1, "AXStaticText"),
    ]);
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot.clone());
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(42), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| {
            (
                value.ok,
                value.message,
                value.used_backend,
                value.verified,
                value.effect,
            )
        }),
        Some((
            true,
            Some(MESSAGE_AX_PRESS_DELIVERED.to_owned()),
            Some(USED_BACKEND_AX_PRESS.to_owned()),
            Some(false),
            Some("unverifiable".to_owned()),
        ))
    );
}

#[test]
fn test_click_indexed_press_button_delivers_ax_press_success_shape() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 9)]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(9), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    let value = result.expect("indexed result");
    assert!(value.ok);
    assert_eq!(value.verified, Some(false));
    assert_eq!(
        value.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(value.effect.as_deref(), Some("unverifiable"));
    assert_eq!(value.message.as_deref(), Some(MESSAGE_AX_PRESS_DELIVERED));
    assert_eq!(value.used_backend.as_deref(), Some(USED_BACKEND_AX_PRESS));
    assert_eq!(value.error, None);
    assert_eq!(value.error_code, None);
    assert_eq!(value.window_id, None);
}

#[test]
fn test_click_indexed_press_static_text_without_press_ancestor_returns_none() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![
        click_node(0, "AXWindow"),
        click_node(1, "AXStaticText"),
    ]);
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_button_without_press_action_returns_none() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![click_node(0, "AXButton")]);
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_indexed_press_modal_allowed_delivers() {
    // Arrange
    let request = base_request();
    let mut snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    snapshot.active_modal = true;
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(3), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.used_backend).as_deref(),
        Some(USED_BACKEND_AX_PRESS)
    );
}

#[test]
fn test_click_indexed_press_prepare_window_failure_returns_it() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let failure = host_failure();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_ax_gate().times(0);
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, Some(failure));
}

#[test]
fn test_click_indexed_press_gate_failure_returns_it() {
    // Arrange
    let request = base_request();
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let failure = host_failure();
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(0))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(failure.clone()));
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result, Some(failure));
}

#[test]
fn test_click_indexed_press_disabled_args_node_refuses() {
    // Arrange
    let request = base_request();
    let mut disabled = press_node(0, "AXButton", 3);
    disabled.enabled = Some(false);
    let snapshot = click_snapshot(vec![disabled]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.used_backend)),
        Some((false, Some(ERROR_DISABLED_TARGET.to_owned()), None))
    );
}

#[test]
fn test_click_indexed_press_disabled_target_ancestor_refuses() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };
    let mut ancestor = press_node(0, "AXButton", 3);
    ancestor.enabled = Some(false);
    let snapshot = click_snapshot(vec![ancestor, click_node(1, "AXStaticText")]);
    let mut host = MockClickAuxHost::new();
    host.expect_snapshot_index_error()
        .with(eq(TARGET_PID), eq(1))
        .times(1)
        .returning(|_, _| None);
    host.expect_snapshot()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(snapshot);
    host.expect_prepare_action_window()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(|_, _| None);
    host.expect_ax_gate()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_DISABLED_TARGET.to_owned())
    );
}

#[test]
fn test_click_indexed_press_degenerate_frame_refuses() {
    // Arrange
    let request = base_request();
    let mut button = press_node(0, "AXButton", 3);
    button.size = Some([0.0, 10.0]);
    let snapshot = click_snapshot(vec![button]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_DEGENERATE_FRAME.to_owned())
    );
}

#[test]
fn test_click_indexed_press_missing_handle_refuses() {
    // Arrange
    let request = base_request();
    let mut button = press_node(0, "AXButton", 3);
    button.handle = None;
    let snapshot = click_snapshot(vec![button]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.and_then(|value| value.error),
        Some(ERROR_NO_CAPTURED_HANDLE.to_owned())
    );
}

#[test]
fn test_click_indexed_press_perform_error_returns_failure_with_backend() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(0),
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(3), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Err(PlatformError::Denied));
    expect_delivery_tail(&mut host);
    host.expect_sleep().times(0);
    host.expect_fresh_snapshot_signature().times(0);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.used_backend, value.verified)),
        Some((
            false,
            Some("permission denied".to_owned()),
            Some(USED_BACKEND_AX_PRESS.to_owned()),
            None
        ))
    );
}

#[test]
fn test_click_indexed_press_verify_after_change_marks_verified() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(0),
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(3), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep()
        .with(eq(Duration::from_millis(30)))
        .times(1)
        .returning(|_| ());
    host.expect_fresh_snapshot_signature()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some("changed".to_owned()));

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (
            value.ok,
            value.verified,
            value.verification_required,
            value.effect,
            value.message
        )),
        Some((
            true,
            Some(true),
            None,
            None,
            Some(MESSAGE_AX_PRESS_DELIVERED.to_owned())
        ))
    );
}

#[test]
fn test_click_indexed_press_verify_after_unchanged_appends_message() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(0),
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let before = observable_ax_state_signature(&snapshot);
    let mut sequence = Sequence::new();
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(3), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep()
        .with(eq(Duration::from_millis(30)))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    host.expect_sleep()
        .with(eq(Duration::from_millis(70)))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    host.expect_sleep()
        .with(eq(Duration::from_millis(150)))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    host.expect_sleep()
        .with(eq(Duration::from_millis(300)))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| ());
    let repeated = before.clone();
    host.expect_fresh_snapshot_signature()
        .with(eq(TARGET_PID))
        .times(4)
        .returning(move |_| Some(repeated.clone()));

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(
        result.map(|value| (
            value.verified,
            value.effect,
            value.verification_required,
            value.message
        )),
        Some((
            Some(false),
            Some("unverifiable".to_owned()),
            Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT.to_owned()),
            Some(format!(
                "{MESSAGE_AX_PRESS_DELIVERED} | {ERROR_POSTCONDITION_NOT_OBSERVED}"
            ))
        ))
    );
    assert_eq!(ERROR_POSTCONDITION_NOT_OBSERVED.len(), 152);
}

#[test]
fn test_click_indexed_press_verify_after_missing_fresh_snapshot_counts_unchanged() {
    // Arrange
    let request = ClickRouteRequest {
        index: Some(0),
        verify_after: true,
        ..ClickRouteRequest::default()
    };
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 3)]);
    let mut host = MockClickAuxHost::new();
    expect_indexed_common(&mut host, &snapshot, &request);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(3), eq("AXPress"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    expect_delivery_tail(&mut host);
    host.expect_sleep().times(4).returning(|_| ());
    host.expect_fresh_snapshot_signature()
        .with(eq(TARGET_PID))
        .times(4)
        .returning(|_| None);

    // Act
    let result = click_indexed_semantic_ax_press(TARGET_PID, &request, &host);

    // Assert
    assert_eq!(result.and_then(|value| value.verified), Some(false));
}

#[test]
fn test_click_recording_verification_failed_result_is_unchanged() {
    // Arrange
    let failure = host_failure();

    // Act
    let result = recording_verification(failure.clone(), true);

    // Assert
    assert_eq!(result, failure);
}

#[test]
fn test_click_recording_verification_changed_keeps_non_unverifiable_effect() {
    // Arrange
    let mut original = unverifiable();
    original.ok = true;
    original.verified = Some(true);
    original.effect = Some("confirmed".to_owned());
    original.verification_required = Some("screenshot".to_owned());

    // Act
    let result = recording_verification(original, true);

    // Assert
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required, None);
    assert_eq!(result.effect.as_deref(), Some("confirmed"));
}

#[test]
fn test_click_recording_verification_changed_clears_unverifiable_effect() {
    // Arrange
    let original = unverifiable();

    // Act
    let result = recording_verification(original, true);

    // Assert
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.effect, None);
    assert_eq!(result.verification_required, None);
}

#[test]
fn test_click_recording_verification_unchanged_joins_existing_message() {
    // Arrange
    let mut original = unverifiable();
    original.effect = None;
    original.verification_required = None;
    original.message = Some("existing".to_owned());

    // Act
    let result = recording_verification(original, false);

    // Assert
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(
        result.message.as_deref(),
        Some(format!("existing | {ERROR_POSTCONDITION_NOT_OBSERVED}").as_str())
    );
}

#[test]
fn test_click_annotate_user_intervention_disabled_env_returns_unchanged() {
    // Arrange
    let original = unverifiable();

    // Act
    let result = annotate_user_intervention(
        original.clone(),
        Some(ClickPoint { x: 0.0, y: 0.0 }),
        Some(ClickPoint { x: 10.0, y: 0.0 }),
        Some("0"),
    );

    // Assert
    assert_eq!(result, original);
}

#[test]
fn test_click_annotate_user_intervention_missing_cursor_returns_unchanged() {
    // Arrange
    let original = unverifiable();

    // Act
    let result = annotate_user_intervention(
        original.clone(),
        Some(ClickPoint { x: 0.0, y: 0.0 }),
        None,
        None,
    );

    // Assert
    assert_eq!(result, original);
}

#[test]
fn test_click_annotate_user_intervention_within_threshold_returns_unchanged() {
    // Arrange
    let original = unverifiable();

    // Act
    let result = annotate_user_intervention(
        original.clone(),
        Some(ClickPoint { x: 0.0, y: 0.0 }),
        Some(ClickPoint { x: 3.0, y: 4.0 }),
        None,
    );

    // Assert
    assert_eq!(result, original);
}

#[test]
fn test_click_annotate_user_intervention_over_threshold_marks_and_appends() {
    // Arrange
    let mut original = unverifiable();
    original.message = Some(MESSAGE_AX_PRESS_DELIVERED.to_owned());

    // Act
    let result = annotate_user_intervention(
        original,
        Some(ClickPoint { x: 0.0, y: 0.0 }),
        Some(ClickPoint { x: 6.0, y: 0.0 }),
        None,
    );

    // Assert
    assert_eq!(result.user_intervened, Some(true));
    assert_eq!(
        result.message.as_deref(),
        Some(format!("{MESSAGE_AX_PRESS_DELIVERED} | {MESSAGE_USER_INTERVENED}").as_str())
    );
    assert_eq!(MESSAGE_USER_INTERVENED.len(), 142);
}

#[test]
fn test_click_modal_route_and_button_eligibility_rules() {
    // Arrange
    let button = click_snapshot(vec![press_node(0, "AXButton", 1)]);
    let mut modal = button.clone();
    modal.active_modal = true;
    let request = base_request();
    let bad_modal_request = ClickRouteRequest {
        index: Some(0),
        button: Button::Right,
        ..ClickRouteRequest::default()
    };
    let static_text = click_snapshot(vec![click_node(0, "AXStaticText")]);
    let ancestor_snapshot = click_snapshot(vec![
        press_node(0, "AXButton", 1),
        click_node(1, "AXStaticText"),
    ]);

    // Act / Assert
    assert_eq!(
        modal_indexed_action_route(&button, 0, &request),
        ModalIndexedActionRoute::NotApplicable
    );
    assert_eq!(
        modal_indexed_action_route(&modal, 0, &request),
        ModalIndexedActionRoute::Allowed
    );
    assert_eq!(
        modal_indexed_action_route(&modal, 0, &bad_modal_request),
        ModalIndexedActionRoute::GuardRefusal
    );
    assert!(should_use_indexed_button_ax_press(&button, 0, &request));
    assert!(!should_use_indexed_button_ax_press(
        &static_text,
        0,
        &request
    ));
    assert_eq!(
        indexed_static_text_ax_press_ancestor(&ancestor_snapshot, 1, &request),
        Some(0)
    );
}

#[test]
fn test_click_degenerate_frame_predicate() {
    // Arrange
    let mut zero = click_node(0, "AXButton");
    zero.size = Some([10.0, 0.0]);
    let mut finite = click_node(0, "AXButton");
    finite.size = None;

    // Act
    let zero_rejected = should_reject_degenerate_frame(&zero);
    let missing_rejected = should_reject_degenerate_frame(&finite);

    // Assert
    assert!(zero_rejected);
    assert!(!missing_rejected);
}

#[test]
fn test_click_deliver_click_states_schedules_delays_and_posts_states() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let sleeps = RefCell::new(Vec::new());
    let states = RefCell::new(Vec::new());

    // Act
    let result = deliver_click_states(
        2,
        40,
        Some(15),
        &control,
        |delay| sleeps.borrow_mut().push(delay),
        |step| {
            states.borrow_mut().push(step.click_state);
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        sleeps.into_inner(),
        vec![Duration::from_millis(15), Duration::from_millis(40)]
    );
    assert_eq!(states.into_inner(), vec![1, 2]);
}

#[test]
fn test_click_deliver_click_states_cancelled_before_start_posts_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let sleeps = RefCell::new(Vec::new());
    let posts = RefCell::new(Vec::new());

    // Act
    let result = deliver_click_states(
        2,
        40,
        Some(15),
        &control,
        |delay| sleeps.borrow_mut().push(delay),
        |step| {
            posts.borrow_mut().push(step.click_state);
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Err(ClickLoopStop::Stopped(StopReason::Cancelled)));
    assert_eq!(sleeps.into_inner(), Vec::<Duration>::new());
    assert_eq!(posts.into_inner(), Vec::<i64>::new());
}

#[test]
fn test_click_deliver_click_states_cancellation_during_sleep_stops_before_post() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_sleep = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let posts = RefCell::new(Vec::new());

    // Act
    let result = deliver_click_states(
        2,
        40,
        Some(15),
        &control,
        |_delay| cancel_in_sleep.cancel(),
        |step| {
            posts.borrow_mut().push(step.click_state);
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Err(ClickLoopStop::Stopped(StopReason::Cancelled)));
    assert_eq!(posts.into_inner(), Vec::<i64>::new());
}

#[test]
fn test_click_deliver_click_states_deadline_exceeded_before_post() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = deliver_click_states(
        1,
        40,
        None,
        &control,
        |_delay| panic!("no sleep expected"),
        |_step| Ok(()),
    );

    // Assert
    assert_eq!(result, Err(ClickLoopStop::Stopped(StopReason::Deadline)));
}

#[test]
fn test_click_deliver_click_states_post_failure_stops() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = deliver_click_states(
        1,
        40,
        None,
        &control,
        |_delay| (),
        |_step| Err(PlatformError::Denied),
    );

    // Assert
    assert_eq!(result, Err(ClickLoopStop::Failed(PlatformError::Denied)));
}

#[test]
fn test_click_route_with_control_cancelled_before_stages_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let host = MockClickRouteHost::new();
    let request = base_request();

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_deadline_before_explicit_channel_returns_deadline() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(5)),
    };
    let mut host = MockClickRouteHost::new();
    host.expect_release_context_menu().times(0);
    host.expect_click_with_explicit_channel().times(0);
    let request = ClickRouteRequest {
        channel: Some("public".to_owned()),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_click_route_with_control_explicit_channel_receives_control() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let seen_control = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen_control_in_host = std::sync::Arc::clone(&seen_control);
    let mut host = MockClickRouteHost::new();
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_click_with_explicit_channel()
        .with(
            eq(TARGET_PID),
            eq(ClickChannel::Public),
            eq(ClickRouteRequest {
                channel: Some("public".to_owned()),
                ..ClickRouteRequest::default()
            }),
            mockall::predicate::always(),
        )
        .times(1)
        .returning(move |_, _, _, control| {
            seen_control_in_host.store(control.is_some(), std::sync::atomic::Ordering::SeqCst);
            marked_result("explicit-controlled")
        });
    let request = ClickRouteRequest {
        channel: Some("public".to_owned()),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert_eq!(result.message.as_deref(), Some("explicit-controlled"));
    assert!(
        seen_control.load(std::sync::atomic::Ordering::SeqCst),
        "route_with_control passes the control to the explicit channel"
    );
}

#[test]
fn test_click_route_with_control_cancelled_during_explicit_channel_release() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_release = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let mut host = MockClickRouteHost::new();
    host.expect_release_context_menu()
        .times(1)
        .returning(move || cancel_in_release.cancel());
    host.expect_click_with_explicit_channel().times(0);
    let request = ClickRouteRequest {
        channel: Some("public".to_owned()),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_cancel_after_menu_stage_stops_route() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_menu = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = base_request();
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq(request.clone()))
        .times(1)
        .returning(move |_, _| {
            cancel_in_menu.cancel();
            None
        });
    host.expect_release_context_menu().times(0);
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_cancel_after_release_public_click_stops_route() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_release = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = base_request();
    let mut host = MockClickRouteHost::new();
    host.expect_release_public_click()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(move |_| cancel_in_release.cancel());
    host.expect_menu_command().times(0);
    host.expect_release_context_menu().times(0);
    host.expect_drop_cached_ax_element().times(0);
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_cancel_after_dropped_element_stops_route() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_drop = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = base_request();
    let mut host = MockClickRouteHost::new();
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
        .returning(move |_| cancel_in_drop.cancel());
    host.expect_indexed_ax_press().times(0);
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_cancel_after_indexed_press_stops_route() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_indexed = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = base_request();
    let mut host = MockClickRouteHost::new();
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
        .returning(move |_, _| {
            cancel_in_indexed.cancel();
            None
        });
    host.expect_anchor().times(0);
    host.expect_burst_validate().times(0);
    host.expect_deliver().times(0);

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_route_with_control_cancel_after_burst_validate_stops_route() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_in_burst = cancel.clone();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = base_request();
    let mut host = MockClickRouteHost::new();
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
        .returning(move |_, _, _| {
            cancel_in_burst.cancel();
            None
        });
    host.expect_deliver().times(0);

    // Act
    let result = route_with_control(TARGET_PID, &request, &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_click_snapshot_menu_bar_target_malformed_parent_chain_returns_false() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(1, "AXStaticText")]);

    // Act
    let result = snapshot_index_is_menu_bar_target(&snapshot, 0);

    // Assert
    assert!(!result);
}

#[test]
fn test_click_snapshot_menu_bar_item_without_bar_parent_returns_false() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXGroup"),
        click_node(1, "AXMenuBarItem"),
    ]);

    // Act
    let result = snapshot_index_is_menu_bar_target(&snapshot, 1);

    // Assert
    assert!(!result);
}

#[test]
fn test_click_snapshot_context_menu_root_accepts_ax_menu_role() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXMenu")]);

    // Act
    let result = snapshot_context_menu_root(&snapshot, 0);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_modal_route_out_of_range_index_is_not_applicable() {
    // Arrange
    let mut modal = click_snapshot(vec![press_node(0, "AXButton", 1)]);
    modal.active_modal = true;

    // Act
    let route = modal_indexed_action_route(&modal, 5, &base_request());

    // Assert
    assert_eq!(route, ModalIndexedActionRoute::NotApplicable);
}

#[test]
fn test_click_modal_route_non_button_target_is_not_applicable() {
    // Arrange
    let mut modal = click_snapshot(vec![click_node(0, "AXStaticText")]);
    modal.active_modal = true;

    // Act
    let route = modal_indexed_action_route(&modal, 0, &base_request());

    // Assert
    assert_eq!(route, ModalIndexedActionRoute::NotApplicable);
}

#[test]
fn test_click_modal_route_button_without_press_action_is_guard_refusal() {
    // Arrange
    let mut modal = click_snapshot(vec![click_node(0, "AXButton")]);
    modal.active_modal = true;

    // Act
    let route = modal_indexed_action_route(&modal, 0, &base_request());

    // Assert
    assert_eq!(route, ModalIndexedActionRoute::GuardRefusal);
}

#[test]
fn test_click_static_text_ancestor_non_single_request_returns_none() {
    // Arrange
    let snapshot = click_snapshot(vec![
        press_node(0, "AXButton", 1),
        click_node(1, "AXStaticText"),
    ]);
    let request = ClickRouteRequest {
        count: 2,
        ..base_request()
    };

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 1, &request);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_static_text_ancestor_active_modal_returns_none() {
    // Arrange
    let mut snapshot = click_snapshot(vec![click_node(0, "AXStaticText")]);
    snapshot.active_modal = true;

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 0, &base_request());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_static_text_ancestor_non_static_target_returns_none() {
    // Arrange
    let snapshot = click_snapshot(vec![click_node(0, "AXButton")]);

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 0, &base_request());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_static_text_ancestor_disabled_target_returns_none() {
    // Arrange
    let mut node = click_node(0, "AXStaticText");
    node.enabled = Some(false);
    let snapshot = click_snapshot(vec![node]);

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 0, &base_request());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_static_text_ancestor_barrier_returns_none() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXWindow"),
        click_node(1, "AXStaticText"),
    ]);

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 1, &base_request());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_static_text_ancestor_walks_to_grandparent_button() {
    // Arrange
    let snapshot = click_snapshot(vec![
        press_node(0, "AXButton", 1),
        click_node(1, "AXGroup"),
        click_node(2, "AXStaticText"),
    ]);

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 2, &base_request());

    // Assert
    assert_eq!(result, Some(0));
}

#[test]
fn test_click_static_text_ancestor_button_without_action_walks_to_root_and_stops() {
    // Arrange
    let snapshot = click_snapshot(vec![
        click_node(0, "AXButton"),
        click_node(1, "AXStaticText"),
    ]);

    // Act
    let result = indexed_static_text_ax_press_ancestor(&snapshot, 1, &base_request());

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_click_should_use_indexed_button_non_single_request_returns_false() {
    // Arrange
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 1)]);
    let request = ClickRouteRequest {
        count: 2,
        ..base_request()
    };

    // Act
    let result = should_use_indexed_button_ax_press(&snapshot, 0, &request);

    // Assert
    assert!(!result);
}

#[test]
fn test_click_should_use_indexed_button_out_of_range_index_returns_false() {
    // Arrange
    let snapshot = click_snapshot(vec![press_node(0, "AXButton", 1)]);

    // Act
    let result = should_use_indexed_button_ax_press(&snapshot, 5, &base_request());

    // Assert
    assert!(!result);
}

#[test]
fn test_click_degenerate_frame_nan_width_is_rejected() {
    // Arrange
    let mut node = click_node(0, "AXButton");
    node.size = Some([f64::NAN, 10.0]);

    // Act
    let rejected = should_reject_degenerate_frame(&node);

    // Assert
    assert!(rejected);
}

#[test]
fn test_click_degenerate_frame_nan_height_is_rejected() {
    // Arrange
    let mut node = click_node(0, "AXButton");
    node.size = Some([10.0, f64::NAN]);

    // Act
    let rejected = should_reject_degenerate_frame(&node);

    // Assert
    assert!(rejected);
}

#[test]
fn test_click_degenerate_frame_negative_width_is_rejected() {
    // Arrange
    let mut node = click_node(0, "AXButton");
    node.size = Some([-1.0, 10.0]);

    // Act
    let rejected = should_reject_degenerate_frame(&node);

    // Assert
    assert!(rejected);
}

#[test]
fn test_click_annotate_user_intervention_without_message_sets_the_warning() {
    // Arrange
    let original = unverifiable();

    // Act
    let result = annotate_user_intervention(
        original,
        Some(ClickPoint { x: 0.0, y: 0.0 }),
        Some(ClickPoint { x: 6.0, y: 0.0 }),
        None,
    );

    // Assert
    assert_eq!(result.user_intervened, Some(true));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_USER_INTERVENED));
}

#[test]
fn test_click_frame_strip_handshake_env_uses_anton_prefix() {
    // Act
    let name = FRAME_STRIP_HANDSHAKE_ENV;

    // Assert
    assert_eq!(name, "ANTON_CU_FRAME_STRIP_HANDSHAKE");
}
