// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shared result envelopes and the captured `OkResult` field set.

use serde_json::{Value, json};

use super::{ErrorCode, OkResult, PermissionRecovery};

fn fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/result/okresult-fieldset.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn error_code_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/result/error-code-catalogue.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

mod res {
    use super::*;

    fn empty_envelope() -> OkResult {
        OkResult {
            error_code: None,
            recovery: None,
            ax_error: None,
            ok: false,
            error: None,
            editor_write_diagnosis: None,
            selected_text: None,
            occluded: None,
            verified: None,
            verification_required: None,
            effect: None,
            message: None,
            used_backend: None,
            foreground_changed: None,
            user_intervened: None,
            window_id: None,
            window_ready: None,
            reused_existing: None,
        }
    }

    fn full_envelope() -> OkResult {
        OkResult {
            error_code: Some("stale_window".to_owned()),
            recovery: Some(PermissionRecovery::accessibility()),
            ax_error: Some(-25_202),
            ok: true,
            error: Some("window_id 7 is no longer available".to_owned()),
            editor_write_diagnosis: Some(json!({"status": "did not verify"})),
            selected_text: Some("selected".to_owned()),
            occluded: Some(false),
            verified: Some(true),
            verification_required: Some("screenshot".to_owned()),
            effect: Some("background_targeted".to_owned()),
            message: Some("done".to_owned()),
            used_backend: Some("ax_insert".to_owned()),
            foreground_changed: Some(false),
            user_intervened: Some(true),
            window_id: Some(98_765),
            window_ready: Some(true),
            reused_existing: Some(false),
        }
    }

    #[test]
    fn res01_okresult_field_set() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let observation = fixture()?;
        let expected_keys = observation["observed"]["coding_keys"]
            .as_array()
            .ok_or_else(|| std::io::Error::other("observed.coding_keys"))?
            .iter()
            .map(|key| {
                key.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| std::io::Error::other("coding key is a string"))
            })
            .collect::<Result<Vec<String>, std::io::Error>>()?;
        let expected_count = observation["observed"]["coding_key_count"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("observed.coding_key_count"))?;

        // Act
        let full_value = serde_json::to_value(full_envelope())?;
        let minimal_value = serde_json::to_value(OkResult {
            ok: true,
            ..empty_envelope()
        })?;
        let full_object = full_value
            .as_object()
            .ok_or_else(|| std::io::Error::other("full envelope is an object"))?;
        let mut actual_keys: Vec<String> = full_object.keys().cloned().collect();
        actual_keys.sort();
        let mut sorted_expected = expected_keys.clone();
        sorted_expected.sort();
        let round_trip: OkResult = serde_json::from_value(full_value.clone())?;
        let minimal_round_trip: OkResult = serde_json::from_value(minimal_value.clone())?;

        // Assert
        assert_eq!(expected_count, 18);
        assert_eq!(expected_keys.len(), 18);
        assert_eq!(actual_keys, sorted_expected);
        assert_eq!(
            observation["observed"]["nil_optionals_omitted"],
            json!(true)
        );
        assert_eq!(
            observation["observed"]["resolved"],
            json!({
                "ax_error_spelling": "ax_error",
                "ax_errors_key_absent": true,
                "value_key_absent": true,
                "extra_keys_beyond_parity_list": ["window_ready", "reused_existing"],
                "window_id_type": "Int64?",
            })
        );
        assert_eq!(
            full_value,
            json!({
                "error_code": "stale_window",
                "recovery": {
                    "permission": "accessibility",
                    "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                    "retry_after": "1",
                },
                "ax_error": -25202,
                "ok": true,
                "error": "window_id 7 is no longer available",
                "editor_write_diagnosis": {"status": "did not verify"},
                "selected_text": "selected",
                "occluded": false,
                "verified": true,
                "verification_required": "screenshot",
                "effect": "background_targeted",
                "message": "done",
                "used_backend": "ax_insert",
                "foreground_changed": false,
                "user_intervened": true,
                "window_id": 98765,
                "window_ready": true,
                "reused_existing": false,
            })
        );
        assert_eq!(minimal_value, json!({"ok": true}));
        assert_eq!(round_trip, full_envelope());
        assert_eq!(
            minimal_round_trip,
            OkResult {
                ok: true,
                ..empty_envelope()
            }
        );
        Ok(())
    }

    #[test]
    fn res02_result_semantics() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let observation = fixture()?;
        let semantics = &observation["observed"]["semantics"];
        let unverified = OkResult {
            ok: true,
            verified: Some(false),
            effect: Some("unverifiable".to_owned()),
            verification_required: Some("screenshot".to_owned()),
            ..empty_envelope()
        };
        let unknown = OkResult {
            ok: true,
            ..empty_envelope()
        };
        let failed = OkResult {
            ok: false,
            error: Some("window_id 7 is no longer available".to_owned()),
            error_code: Some("stale_window".to_owned()),
            ..empty_envelope()
        };

        // Act
        let unverified_value = serde_json::to_value(unverified)?;
        let unknown_value = serde_json::to_value(unknown)?;
        let failed_value = serde_json::to_value(failed)?;
        let unverified_object = unverified_value
            .as_object()
            .ok_or_else(|| std::io::Error::other("unverified envelope is an object"))?;
        let unknown_object = unknown_value
            .as_object()
            .ok_or_else(|| std::io::Error::other("unknown envelope is an object"))?;

        // Assert
        assert_eq!(
            semantics,
            &json!({
                "words": [
                    "ok",
                    "verified",
                    "effect",
                    "verification_required",
                    "error_code",
                ],
                "unverifiable_effect": "unverifiable",
                "verification_required_screenshot": "screenshot",
                "nil_not_false": true,
            })
        );
        assert_eq!(
            unverified_value,
            json!({
                "ok": true,
                "verified": false,
                "effect": semantics["unverifiable_effect"],
                "verification_required": semantics["verification_required_screenshot"],
            })
        );
        assert_eq!(unknown_value, json!({"ok": true}));
        assert_eq!(unknown_object.get("verified"), None);
        assert_eq!(unverified_object.get("verified"), Some(&json!(false)));
        assert_ne!(
            unknown_object.get("verified"),
            unverified_object.get("verified")
        );
        assert_eq!(
            failed_value,
            json!({
                "ok": false,
                "error": "window_id 7 is no longer available",
                "error_code": "stale_window",
            })
        );
        Ok(())
    }

    #[test]
    fn res08_error_code_catalogue() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let fixture = error_code_fixture()?;
        let observed = &fixture["observed"];
        let entries = observed["entries"]
            .as_array()
            .ok_or_else(|| std::io::Error::other("observed.entries"))?;
        let fixture_codes: Vec<String> = entries
            .iter()
            .map(|entry| {
                entry["value"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| std::io::Error::other("entries value"))
            })
            .collect::<Result<Vec<String>, std::io::Error>>()?;
        let excluded: Vec<String> = observed["excluded_plan_named_tokens"]
            .as_array()
            .ok_or_else(|| std::io::Error::other("excluded_plan_named_tokens"))?
            .iter()
            .map(|entry| {
                entry["token"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| std::io::Error::other("excluded token"))
            })
            .collect::<Result<Vec<String>, std::io::Error>>()?;
        let target_codes: Vec<String> = ErrorCode::ALL
            .iter()
            .map(|code| code.as_str().to_owned())
            .collect();
        let parsed: Vec<ErrorCode> = fixture_codes
            .iter()
            .map(|value| ErrorCode::from_wire(value))
            .collect();
        let json_codes: Vec<Value> = parsed
            .iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<Value>, serde_json::Error>>()?;
        let unknown = ErrorCode::from_wire("future_code");
        let unknown_value = serde_json::to_value(&unknown)?;
        let unknown_round_trip: ErrorCode = serde_json::from_value(json!("future_code"))?;
        let effect_unverifiable = OkResult {
            ok: true,
            verified: Some(false),
            effect: Some("unverifiable".to_owned()),
            verification_required: Some("screenshot".to_owned()),
            ..empty_envelope()
        };
        let effect_ax_window_move = OkResult {
            ok: true,
            effect: Some("ax_window_move".to_owned()),
            ..empty_envelope()
        };

        // Act
        let effect_unverifiable_value = serde_json::to_value(&effect_unverifiable)?;
        let effect_ax_window_move_value = serde_json::to_value(&effect_ax_window_move)?;

        // Assert
        assert_eq!(observed["complete"], json!(false));
        assert_eq!(observed["error_code_count"], json!(19));
        assert_eq!(entries.len(), 19);
        assert_eq!(fixture_codes.len(), 19);
        assert_eq!(target_codes, fixture_codes);
        assert!(
            parsed
                .iter()
                .all(|code| !matches!(code, ErrorCode::Unknown(_)))
        );
        assert_eq!(
            parsed
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect::<Vec<String>>(),
            fixture_codes
        );
        assert_eq!(
            json_codes,
            fixture_codes
                .iter()
                .map(|code| json!(code))
                .collect::<Vec<Value>>()
        );
        assert!(
            crate::uds::dispatch::ERROR_CODES
                .iter()
                .all(|code| target_codes.iter().any(|target| target == code))
        );
        assert_eq!(
            crate::uds::dispatch::RESPONSE_TOO_LARGE,
            "response_too_large"
        );
        assert_eq!(
            target_codes
                .iter()
                .filter(|code| matches!(code.as_str(), "disconnected" | "feature_disabled"))
                .count(),
            2
        );
        assert_eq!(
            (
                crate::tools::system_state::ERROR_CODE_INVALID_ARGUMENTS,
                crate::tools::system_state::ERROR_CODE_TARGET_NOT_FOUND,
                crate::tools::system_state::ERROR_CODE_OBSERVER_UNAVAILABLE,
                crate::tools::system_state::ERROR_CODE_SUBSCRIPTION_CAPACITY,
                crate::tools::system_state::ERROR_CODE_SUBSCRIPTION_NOT_FOUND,
            ),
            (
                "invalid_arguments",
                "target_not_found",
                "observer_unavailable",
                "subscription_capacity",
                "subscription_not_found",
            )
        );
        assert_eq!(
            (
                crate::error::ObservedErrorCode::StaleWindow.as_str(),
                crate::input::context_menu::ERROR_CODE_NATIVE_SHEET_GUARD,
            ),
            ("stale_window", "native_sheet_guard")
        );
        assert_eq!(excluded, vec!["ax_window_move", "unverifiable"]);
        assert_eq!(
            target_codes
                .iter()
                .filter(|code| excluded.iter().any(|token| token == *code))
                .count(),
            0
        );
        assert_eq!(
            ErrorCode::from_wire("ax_window_move"),
            ErrorCode::Unknown("ax_window_move".to_owned())
        );
        assert_eq!(
            ErrorCode::from_wire("unverifiable"),
            ErrorCode::Unknown("unverifiable".to_owned())
        );
        assert_eq!(
            serde_json::to_value(ErrorCode::from_wire("unverifiable"))?,
            json!("unverifiable")
        );
        assert_eq!(
            effect_unverifiable_value,
            json!({
                "ok": true,
                "verified": false,
                "effect": "unverifiable",
                "verification_required": "screenshot",
            })
        );
        assert_eq!(effect_unverifiable_value.get("error_code"), None);
        assert_eq!(
            effect_ax_window_move_value,
            json!({"ok": true, "effect": "ax_window_move"})
        );
        assert_eq!(effect_ax_window_move_value.get("error_code"), None);
        assert_eq!(unknown, ErrorCode::Unknown("future_code".to_owned()));
        assert_eq!(unknown.as_str(), "future_code");
        assert_eq!(unknown_value, json!("future_code"));
        assert_eq!(unknown_round_trip, unknown);
        Ok(())
    }
}
