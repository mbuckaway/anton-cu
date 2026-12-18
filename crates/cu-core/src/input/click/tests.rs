// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for click channel validation, routing order and diagnostics.

use std::time::Duration;

use mockall::predicate::eq;

use crate::input::verify::unverifiable;
use crate::result::OkResult;
use crate::tools::click::{Args, Button, Channel};

use super::{
    BurstActionContext, ClickAnchor, ClickChannel, ClickDelivery, ClickRouteRequest, ClickStep,
    DIAGNOSTIC_SEPARATOR, ERROR_INVALID_CHANNEL, MESSAGE_UNVERIFIED, MockClickRouteHost,
    TITLE_DRIFT_PREFIX, TITLE_DRIFT_SEPARATOR, TITLE_DRIFT_SUFFIX,
    USED_BACKEND_BACKGROUND_TARGETED, VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
    channel_error_result, click_steps, join_diagnostics, parse_channel, route, title_drift_warning,
    unconfirmed_delivery,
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
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_indexed_ax_press()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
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
        )
        .times(1)
        .returning(|_, _, _| marked_result("explicit"));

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
        )
        .times(1)
        .returning(|_, _, _| marked_result("skylight"));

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
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Some(marked_result("menu")));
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
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_indexed_ax_press()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Some(marked_result("indexed")));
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
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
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
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
    host.expect_release_context_menu().times(1).returning(|| ());
    host.expect_drop_cached_ax_element()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| ());
    host.expect_indexed_ax_press()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| None);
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
