// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the frozen tool catalog, alias map, dispatch and pseudo-tools.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::io;

use serde_json::{Map, Value, json};

use super::{alias, all_schemas, control_panel, registry, schema_for};
use crate::platform::{AppEntry, AppUsage, MockProcessAndWindows, PlatformError};

fn tool_schemas_artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/tool-schemas.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn protocol_artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn tools_fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/tools/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn strip_descriptions(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("description");
            for child in object.values_mut() {
                strip_descriptions(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_descriptions(item);
            }
        }
        _ => {}
    }
}

/// The artifact's `debug_tap` position in `methodsInEnumOrder` (DEC-1).
const DEBUG_TAP_ENUM_INDEX: usize = 17;

/// The artifact's `methodsInEnumOrder` length.
const ARTIFACT_METHOD_COUNT: usize = 21;

fn artifact_methods(artifact: &Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    string_array(&artifact["methodsInEnumOrder"], "methodsInEnumOrder")
}

fn release_methods(artifact: &Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let methods = artifact_methods(artifact)?;
    if methods.len() != ARTIFACT_METHOD_COUNT {
        return Err(io::Error::other(format!(
            "methodsInEnumOrder has {} names, expected {ARTIFACT_METHOD_COUNT}",
            methods.len()
        ))
        .into());
    }
    let debug_tap_at = methods
        .get(DEBUG_TAP_ENUM_INDEX)
        .map(String::as_str)
        .ok_or_else(|| io::Error::other("methodsInEnumOrder has no index 17"))?;
    if debug_tap_at != "debug_tap" {
        return Err(io::Error::other("methodsInEnumOrder index 17 is not debug_tap").into());
    }
    Ok(methods
        .into_iter()
        .enumerate()
        .filter(|(index, _)| *index != DEBUG_TAP_ENUM_INDEX)
        .map(|(_, name)| name)
        .collect())
}

fn schema_pair(name: &str) -> Result<(Value, Value), Box<dyn std::error::Error>> {
    let artifact = tool_schemas_artifact()?;
    let entries = artifact["schemas"]
        .as_array()
        .ok_or_else(|| io::Error::other("schemas"))?;
    let entry = entries
        .iter()
        .find(|entry| entry["name"].as_str() == Some(name))
        .ok_or_else(|| io::Error::other(format!("missing artifact schema {name}")))?;
    let mut expected = entry["inputSchema"].clone();
    strip_descriptions(&mut expected);
    let actual = schema_for(name)
        .ok_or_else(|| io::Error::other(format!("missing generated schema {name}")))?;
    Ok((actual, expected))
}

fn schema_fixture(name: &str) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let file_name = name.replace('_', "-");
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/tools/{file_name}-schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    let fixture: Value = serde_json::from_str(&text)?;
    let mut input = fixture["inputSchema"].clone();
    strip_descriptions(&mut input);
    let matches = fixture["hello_tools_list_schema_sha256_matches"]
        .as_bool()
        .ok_or_else(|| io::Error::other("hello_tools_list_schema_sha256_matches"))?;
    Ok((input, matches))
}

fn string_array(value: &Value, what: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let items = value
        .as_array()
        .ok_or_else(|| io::Error::other(format!("{what} is not an array")))?;
    let mut names = Vec::new();
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| io::Error::other(format!("{what} item is not a string")))?;
        names.push(text.to_owned());
    }
    Ok(names)
}

fn differing_positions(left: &[String], right: &[String]) -> Vec<usize> {
    left.iter()
        .zip(right.iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(index, _)| index)
        .collect()
}

fn alias_map_value() -> Value {
    let mut map = Map::new();
    for (canonical, aliases) in alias::ALIASES {
        let values: Vec<Value> = aliases.iter().map(|alias| json!(alias)).collect();
        map.insert((*canonical).to_owned(), Value::Array(values));
    }
    Value::Object(map)
}

fn alias_keys_in_schemas() -> Vec<String> {
    let mut alias_names = BTreeSet::new();
    for (_, aliases) in alias::ALIASES {
        for alias in *aliases {
            alias_names.insert((*alias).to_owned());
        }
    }
    let mut found = BTreeSet::new();
    for (_, schema) in all_schemas() {
        collect_matching_keys(&schema, &alias_names, &mut found);
    }
    found.into_iter().collect()
}

fn collect_matching_keys(value: &Value, wanted: &BTreeSet<String>, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                if wanted.contains(key) {
                    found.insert(key.clone());
                }
                collect_matching_keys(child, wanted, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_matching_keys(item, wanted, found);
            }
        }
        _ => {}
    }
}

fn native_intersection() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let artifact = tool_schemas_artifact()?;
    let native = artifact["native"]
        .as_object()
        .ok_or_else(|| io::Error::other("native"))?;
    let mut intersection: Option<BTreeSet<String>> = None;
    for value in native.values() {
        let keys: BTreeSet<String> = string_array(value, "native entry")?.into_iter().collect();
        intersection = Some(match intersection {
            None => keys,
            Some(current) => current.intersection(&keys).cloned().collect(),
        });
    }
    let mut keys: Vec<String> = intersection
        .ok_or_else(|| io::Error::other("no native entries"))?
        .into_iter()
        .collect();
    keys.sort();
    Ok(keys)
}

fn native_contains_generic_keys() -> Result<bool, Box<dyn std::error::Error>> {
    let artifact = tool_schemas_artifact()?;
    let native = artifact["native"]
        .as_object()
        .ok_or_else(|| io::Error::other("native"))?;
    let mut present = true;
    for value in native.values() {
        let keys = string_array(value, "native entry")?;
        for generic in alias::GENERIC_KEYS {
            present = present && keys.iter().any(|key| key == generic);
        }
    }
    Ok(present)
}

fn unknown_tool_error(name: &str) -> Result<registry::UnknownTool, Box<dyn std::error::Error>> {
    match registry::resolve(name) {
        Err(error) => Ok(error),
        Ok(_) => Err(io::Error::other(format!("{name} resolved unexpectedly")).into()),
    }
}

fn all_alias_args() -> Map<String, Value> {
    let mut map = Map::new();
    for (_, aliases) in alias::ALIASES {
        for alias in *aliases {
            map.insert((*alias).to_owned(), json!(alias));
        }
    }
    map
}

fn normalized_aliases_expected() -> Map<String, Value> {
    let mut expected = Map::new();
    for (canonical, aliases) in alias::ALIASES {
        if let Some(first) = aliases.first() {
            expected.insert((*canonical).to_owned(), json!(first));
        }
    }
    expected
}

fn boolean_args(
    running_only: Option<Value>,
    include_usage: Option<Value>,
    sort_by_usage: Option<Value>,
) -> Map<String, Value> {
    let mut map = Map::new();
    if let Some(value) = running_only {
        map.insert("running_only".to_owned(), value);
    }
    if let Some(value) = include_usage {
        map.insert("include_usage".to_owned(), value);
    }
    if let Some(value) = sort_by_usage {
        map.insert("sort_by_usage".to_owned(), value);
    }
    map
}

mod schema {
    use super::*;

    #[test]
    fn sch01_list_apps() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("list_apps")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch02_list_windows() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("list_windows")?;
        let fixture = tools_fixture("list-windows-extra-args.json")?;
        let observed = &fixture["observed"];
        let extra_keys: Vec<String> = observed["extra_observation_args"]
            .as_array()
            .ok_or_else(|| io::Error::other("extra_observation_args"))?
            .iter()
            .map(|entry| {
                entry["key"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| io::Error::other("extra_observation_args key"))
            })
            .collect::<Result<Vec<String>, io::Error>>()?;
        let mut arguments = Map::new();
        arguments.insert("app".to_owned(), json!("Ada"));
        arguments.insert("pid".to_owned(), json!(42));
        arguments.insert("window_id".to_owned(), json!(7));
        arguments.insert("mode".to_owned(), json!("ax"));
        arguments.insert("snapshot_id".to_owned(), json!("snap-1"));
        arguments.insert("view".to_owned(), json!("compact"));
        arguments.insert("offset".to_owned(), json!(0));
        arguments.insert("limit".to_owned(), json!(10));
        arguments.insert(
            "rect".to_owned(),
            json!({"x": 0, "y": 0, "width": 10, "height": 10}),
        );
        arguments.insert("screenshot_detail".to_owned(), json!("standard"));
        arguments.insert("disable_diff".to_owned(), json!(false));
        arguments.insert("additional_window_ids".to_owned(), json!([8, 9]));
        arguments.insert("unknown_extra_key".to_owned(), json!(true));
        let mut bad_pid = arguments.clone();
        bad_pid.insert("pid".to_owned(), json!("not-a-number"));
        let mut bad_mode = arguments.clone();
        bad_mode.insert("mode".to_owned(), json!("bogus"));

        // Act
        let decoded =
            crate::tools::list_windows::from_arguments(&arguments).map_err(io::Error::other)?;
        let failures = (
            crate::tools::list_windows::from_arguments(&bad_pid),
            crate::tools::list_windows::from_arguments(&bad_mode),
        );
        let failure_response = crate::tools::list_windows::Result::failure(
            crate::tools::list_windows::ERROR_INVALID_ARGS,
        )
        .into_value();

        // Assert
        assert_eq!(actual, expected);
        assert_eq!(
            extra_keys,
            vec![
                "window_id".to_owned(),
                "mode".to_owned(),
                "snapshot_id".to_owned(),
                "view".to_owned(),
                "offset".to_owned(),
                "limit".to_owned(),
                "rect".to_owned(),
                "screenshot_detail".to_owned(),
                "disable_diff".to_owned(),
                "additional_window_ids".to_owned(),
            ]
        );
        assert_eq!(
            decoded,
            crate::tools::list_windows::Args {
                app: Some("Ada".to_owned()),
                pid: Some(42),
            }
        );
        assert_eq!(
            failures,
            (
                Err(crate::tools::list_windows::ListWindowsError::InvalidArguments),
                Err(crate::tools::list_windows::ListWindowsError::InvalidArguments),
            )
        );
        assert_eq!(failure_response, observed["decode_failure"]["response"]);
        assert_eq!(
            json!(crate::tools::list_windows::ERROR_INVALID_ARGS),
            observed["decode_failure"]["response"]["error"]
        );
        assert_eq!(
            observed["decode"]["fields_read_by_handler"],
            json!(["pid", "app"])
        );
        Ok(())
    }

    #[test]
    fn sch03_get_window() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("get_window")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch04_launch_app() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("launch_app")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch05_get_app_state() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("get_app_state")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch06_get_window_state() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("get_window_state")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch07_activate_window() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("activate_window")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch08_click() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("click")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch09_type_text() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("type_text")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch10_press_key() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("press_key")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch11_scroll() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("scroll")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch12_set_value() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("set_value")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch13_perform_secondary_action() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("perform_secondary_action")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch14_select_text() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("select_text")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch15_drag() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("drag")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch16_paste() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("paste")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch17_drag_paths() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("drag_paths")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch18_debug_tap() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("debug_tap")?;

        // Act / Assert
        assert_eq!(actual, expected);
        Ok(())
    }

    #[test]
    fn sch21_alias_map() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = tool_schemas_artifact()?;

        // Act
        let actual = alias_map_value();

        // Assert
        assert_eq!(actual, artifact["aliases"]);
        assert_eq!(alias_keys_in_schemas(), Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn sch22_generic_key_set() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let actual: Vec<String> = alias::GENERIC_KEYS
            .iter()
            .map(|key| (*key).to_owned())
            .collect();
        let fixture = tools_fixture("alias-acceptance.json")?;
        let observed = &fixture["observed"];
        let fixture_generic = string_array(&observed["generic_key_set"], "generic_key_set")?;
        let expected = native_intersection()?;
        let native = observed["native_keys_by_tool"]
            .as_object()
            .ok_or_else(|| io::Error::other("native_keys_by_tool"))?;
        let native_sets: Vec<BTreeSet<String>> = native
            .values()
            .map(|value| {
                string_array(value, "native_keys_by_tool entry")
                    .map(|keys| keys.into_iter().collect())
            })
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
        let all_tools_contain = native
            .values()
            .map(|value| string_array(value, "native_keys_by_tool entry"))
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?
            .iter()
            .all(|keys| {
                fixture_generic
                    .iter()
                    .all(|generic| keys.iter().any(|key| key == generic))
            });
        let first_set = native_sets
            .first()
            .cloned()
            .ok_or_else(|| io::Error::other("no native entries"))?;
        let mut fixture_intersection: Vec<String> = native_sets
            .iter()
            .skip(1)
            .fold(first_set, |current, set| {
                current.intersection(set).cloned().collect()
            })
            .into_iter()
            .collect();
        fixture_intersection.sort();
        let mut sorted_generic = fixture_generic.clone();
        sorted_generic.sort();
        let fixture_alias_map = observed["alias_map"]
            .as_object()
            .ok_or_else(|| io::Error::other("alias_map"))?;
        let mut raw: Map<String, Value> = fixture_alias_map
            .values()
            .flat_map(|aliases| aliases.as_array().into_iter().flatten())
            .filter_map(|alias| alias.as_str().map(|name| (name.to_owned(), json!(name))))
            .collect();
        let expected_normalised: Map<String, Value> = fixture_alias_map
            .iter()
            .filter_map(|(canonical, aliases)| {
                aliases
                    .as_array()
                    .and_then(|items| items.first())
                    .map(|first| (canonical.clone(), first.clone()))
            })
            .collect();
        let unrecovered = observed["unrecovered"]
            .as_array()
            .ok_or_else(|| io::Error::other("unrecovered"))?;
        let unrecovered_fields: Vec<String> = unrecovered
            .iter()
            .map(|item| {
                item["field"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| io::Error::other("unrecovered field"))
            })
            .collect::<Result<Vec<String>, io::Error>>()?;
        let mut unresolved = Map::new();
        unresolved.insert("window".to_owned(), json!(7));
        unresolved.insert("direction".to_owned(), json!("up"));
        unresolved.insert("pages".to_owned(), json!(2));
        let before = unresolved.clone();
        let scroll_args: crate::tools::scroll::Args = serde_json::from_value(json!({
            "direction": "up",
            "pages": 2,
            "window": 7,
        }))?;

        // Act
        alias::normalise(&mut raw);
        alias::normalise(&mut unresolved);

        // Assert
        assert_eq!(actual, expected);
        assert_eq!(actual, fixture_generic);
        assert_eq!(fixture_intersection, sorted_generic);
        assert_eq!(native.len(), registry::TAG_ORDER.len());
        assert_eq!(
            registry::TAG_ORDER
                .iter()
                .filter(|name| !native.contains_key(**name))
                .collect::<Vec<_>>(),
            Vec::<&&str>::new()
        );
        assert!(all_tools_contain);
        assert!(native_contains_generic_keys()?);
        assert_eq!(alias_map_value(), observed["alias_map"]);
        assert_eq!(raw, expected_normalised);
        assert_eq!(
            unrecovered_fields,
            vec![
                "window".to_owned(),
                "scroll.direction".to_owned(),
                "scroll.pages".to_owned(),
            ]
        );
        assert!(unrecovered.iter().all(|item| item["meaning"].is_null()));
        assert_eq!(observed["window"]["meaning"], Value::Null);
        assert_eq!(observed["window"]["decoded_field"], Value::Null);
        assert_eq!(observed["window"]["status"], json!("unrecovered"));
        assert_eq!(observed["scroll"]["direction"]["meaning"], Value::Null);
        assert_eq!(
            observed["scroll"]["direction"]["decoded_field"],
            Value::Null
        );
        assert_eq!(
            observed["scroll"]["direction"]["status"],
            json!("unrecovered")
        );
        assert_eq!(observed["scroll"]["pages"]["meaning"], Value::Null);
        assert_eq!(observed["scroll"]["pages"]["decoded_field"], Value::Null);
        assert_eq!(observed["scroll"]["pages"]["status"], json!("unrecovered"));
        assert_eq!(unresolved, before);
        assert_eq!(scroll_args, crate::tools::scroll::Args::default());
        assert!(actual.contains(&"window".to_owned()));
        assert!(!actual.contains(&"direction".to_owned()));
        assert!(!actual.contains(&"pages".to_owned()));
        assert_eq!(
            alias::ALIASES
                .iter()
                .flat_map(|(canonical, aliases)| {
                    std::iter::once(*canonical).chain(aliases.iter().copied())
                })
                .filter(|name| ["window", "direction", "pages"].contains(name))
                .collect::<Vec<_>>(),
            Vec::<&str>::new()
        );
        Ok(())
    }

    #[test]
    fn sch24_tag_vs_catalog_order() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected_tag = string_array(&artifact["methodsInEnumOrder"], "methods")?;
        let expected_catalog = string_array(&artifact["tools"], "tools")?;
        let tag_order: Vec<String> = registry::TAG_ORDER
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let catalog_order: Vec<String> = registry::CATALOG_ORDER
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let differing = differing_positions(&tag_order, &catalog_order);
        let called = Cell::new(None);

        // Act
        let tag = registry::dispatch("paste", |dispatched| called.set(Some(dispatched)))?;

        // Assert
        assert_eq!(
            (
                tag_order,
                catalog_order,
                differing,
                tag,
                called.get(),
                tag.index(),
                registry::CATALOG_ORDER
                    .iter()
                    .position(|name| *name == "paste")
            ),
            (
                expected_tag,
                expected_catalog,
                vec![9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 20],
                registry::ToolTag::Paste,
                Some(registry::ToolTag::Paste),
                15,
                Some(9)
            )
        );
        Ok(())
    }

    #[test]
    fn sch25_unknown_tool_sentinel() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let name = "bogus";
        let error = unknown_tool_error(name)?;
        let dispatched = registry::dispatch(name, |_| ());

        // Act / Assert
        assert_eq!(
            (
                registry::UNKNOWN_TOOL_SENTINEL,
                registry::UNKNOWN_TOOL_SENTINEL as usize,
                registry::ToolTag::ALL.len(),
                registry::ToolTag::from_index(registry::UNKNOWN_TOOL_SENTINEL),
                error.name(),
                error.to_string(),
                dispatched
            ),
            (
                0x15,
                21,
                21,
                None,
                "bogus",
                "unknown tool: bogus".to_owned(),
                Err(registry::UnknownTool::new("bogus"))
            )
        );
        Ok(())
    }

    #[test]
    fn sch26_subscribe_system_state_schema() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("subscribe_system_state")?;
        let (fixture, fixture_matches) = schema_fixture("subscribe_system_state")?;

        // Act / Assert
        assert_eq!(actual, expected);
        assert_eq!(actual, fixture);
        assert!(
            fixture_matches,
            "the fixture schema hash matches the hello list"
        );
        Ok(())
    }

    #[test]
    fn sch27_get_system_state_schema() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("get_system_state")?;
        let (fixture, fixture_matches) = schema_fixture("get_system_state")?;

        // Act / Assert
        assert_eq!(actual, expected);
        assert_eq!(actual, fixture);
        assert!(
            fixture_matches,
            "the fixture schema hash matches the hello list"
        );
        Ok(())
    }

    #[test]
    fn sch28_unsubscribe_system_state_schema() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let (actual, expected) = schema_pair("unsubscribe_system_state")?;
        let (fixture, fixture_matches) = schema_fixture("unsubscribe_system_state")?;

        // Act / Assert
        assert_eq!(actual, expected);
        assert_eq!(actual, fixture);
        assert!(
            fixture_matches,
            "the fixture schema hash matches the hello list"
        );
        Ok(())
    }

    #[test]
    fn test_alias_normalise_maps_all_aliases_and_removes_them() {
        // Arrange
        let mut args = all_alias_args();

        // Act
        alias::normalise(&mut args);

        // Assert
        assert_eq!(args, normalized_aliases_expected());
    }

    #[test]
    fn test_alias_normalise_keeps_the_canonical_value_when_both_exist() {
        // Arrange
        let mut args = Map::new();
        args.insert("window_id".to_owned(), json!("canonical"));
        args.insert("windowId".to_owned(), json!("alias"));
        args.insert("id".to_owned(), json!("other"));

        // Act
        alias::normalise(&mut args);

        // Assert
        assert_eq!(
            args,
            Map::from_iter([("window_id".to_owned(), json!("canonical"))])
        );
    }

    #[test]
    fn test_alias_normalise_leaves_unknown_keys_untouched() {
        // Arrange
        let mut args = Map::new();
        args.insert("window".to_owned(), json!("untouched"));
        args.insert("other".to_owned(), json!(7));

        // Act
        alias::normalise(&mut args);

        // Assert
        assert_eq!(
            args,
            Map::from_iter([
                ("window".to_owned(), json!("untouched")),
                ("other".to_owned(), json!(7)),
            ])
        );
    }

    #[test]
    fn test_registry_tool_tag_names_follow_tag_order() {
        // Arrange
        let names: Vec<&str> = registry::ToolTag::ALL
            .iter()
            .map(|tag| tag.name())
            .collect();
        let roundtrip: Vec<Option<registry::ToolTag>> = registry::ToolTag::ALL
            .iter()
            .map(|tag| registry::ToolTag::from_index(tag.index()))
            .collect();
        let expected_roundtrip: Vec<Option<registry::ToolTag>> = registry::ToolTag::ALL
            .iter()
            .map(|tag| Some(*tag))
            .collect();

        // Act / Assert
        assert_eq!(names, registry::TAG_ORDER.to_vec());
        assert_eq!(roundtrip, expected_roundtrip);
    }

    #[test]
    fn test_catalog_schema_for_unknown_tool_returns_none() {
        // Act
        let result = schema_for("control_panel.open");

        // Assert
        assert_eq!(result, None);
    }

    #[test]
    fn test_catalog_all_schemas_covers_every_tool_once() {
        // Act
        let names: Vec<&str> = all_schemas().into_iter().map(|(name, _)| name).collect();

        // Assert
        assert_eq!(names, registry::TAG_ORDER.to_vec());
    }

    #[test]
    fn test_registry_release_order_omits_debug_tap_in_enum_order()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected = release_methods(&artifact)?;

        // Act
        let from_methods: Vec<String> = registry::methods(false)
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let from_constant: Vec<String> = registry::RELEASE_TAG_ORDER
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Assert
        assert_eq!(from_methods, expected);
        assert_eq!(from_constant, expected);
        assert_eq!(expected.len(), 20);
        Ok(())
    }

    #[test]
    fn test_registry_methods_with_debug_tap_return_the_21_names()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected = artifact_methods(&artifact)?;

        // Act
        let actual: Vec<String> = registry::methods(true)
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Assert
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), 21);
        assert!(actual.contains(&"debug_tap".to_owned()));
        Ok(())
    }

    #[test]
    fn test_registry_active_methods_omit_debug_tap_by_default() {
        // Act
        let actual = registry::active_methods();

        // Assert
        if cfg!(feature = "debug-tap") {
            assert_eq!(actual, registry::TAG_ORDER.as_slice());
            assert_eq!(actual.len(), 21);
            assert!(actual.contains(&"debug_tap"));
        } else {
            assert_eq!(actual, registry::RELEASE_TAG_ORDER.as_slice());
            assert_eq!(actual.len(), 20);
            assert!(!actual.contains(&"debug_tap"));
        }
    }

    #[test]
    fn test_registry_tag_order_matches_artifact_enum_order()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected = artifact_methods(&artifact)?;
        let actual: Vec<String> = registry::TAG_ORDER
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Act
        let debug_tap_at = actual.get(DEBUG_TAP_ENUM_INDEX).cloned();

        // Assert
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), ARTIFACT_METHOD_COUNT);
        assert_eq!(debug_tap_at.as_deref(), Some("debug_tap"));
        Ok(())
    }

    #[test]
    fn test_registry_methods_false_match_artifact_without_debug_tap()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected = release_methods(&artifact)?;
        let from_methods: Vec<String> = registry::methods(false)
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let from_constant: Vec<String> = registry::RELEASE_TAG_ORDER
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Act / Assert
        assert_eq!(from_methods, expected);
        assert_eq!(from_constant, expected);
        assert_eq!(from_methods.len(), ARTIFACT_METHOD_COUNT - 1);
        assert!(!from_methods.contains(&"debug_tap".to_owned()));
        Ok(())
    }

    #[test]
    fn test_registry_methods_true_match_the_21_artifact_methods()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let expected = artifact_methods(&artifact)?;
        let actual: Vec<String> = registry::methods(true)
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Act / Assert
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), ARTIFACT_METHOD_COUNT);
        Ok(())
    }

    #[test]
    fn test_registry_active_methods_match_artifact_for_feature_state()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let artifact = protocol_artifact()?;
        let enabled = cfg!(feature = "debug-tap");
        let expected = if enabled {
            artifact_methods(&artifact)?
        } else {
            release_methods(&artifact)?
        };
        let actual: Vec<String> = registry::active_methods()
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        // Act / Assert
        assert_eq!(actual, expected);
        assert_eq!(
            actual.len(),
            if enabled { 21 } else { 20 },
            "active method count"
        );
        assert_eq!(actual.contains(&"debug_tap".to_owned()), enabled);
        Ok(())
    }

    fn expected_active_resolution() -> Result<registry::ToolTag, registry::UnknownTool> {
        if crate::tools::debug_tap::available() {
            Ok(registry::ToolTag::DebugTap)
        } else {
            Err(registry::UnknownTool::new("debug_tap"))
        }
    }

    #[test]
    fn test_registry_resolve_active_returns_the_tag_for_an_active_tool() {
        // Act
        let result = registry::resolve_active("list_apps");

        // Assert
        assert_eq!(result, Ok(registry::ToolTag::ListApps));
    }

    #[test]
    fn test_registry_resolve_active_rejects_an_unknown_name() {
        // Act
        let result = registry::resolve_active("bogus");

        // Assert
        assert_eq!(result, Err(registry::UnknownTool::new("bogus")));
    }

    #[test]
    fn test_registry_resolve_active_debug_tap_follows_the_feature_state() {
        // Act
        let result = registry::resolve_active("debug_tap");

        // Assert
        assert_eq!(result, expected_active_resolution());
    }

    #[test]
    fn test_registry_unknown_tool_display_uses_the_unknown_tool_prefix() {
        // Arrange
        let error = registry::UnknownTool::new("debug_tap");

        // Act
        let text = error.to_string();

        // Assert
        assert_eq!(text, "unknown tool: debug_tap");
    }
}

mod alias_decode {
    use super::*;

    #[test]
    fn test_decode_arguments_get_app_state_accepts_alias_keys()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("windowId".to_owned(), json!(7)),
            ("additionalScreenshotWindowIDs".to_owned(), json!([3, 4])),
            ("disableDiff".to_owned(), json!(true)),
        ]);

        // Act
        let args =
            super::super::get_app_state::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            (
                args.window_id,
                args.additional_window_ids,
                args.disable_diff
            ),
            (Some(7), Some(vec![3, 4]), Some(true))
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_get_app_state_prefers_canonical_values_over_aliases()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("window_id".to_owned(), json!(7)),
            ("windowId".to_owned(), json!(9)),
            ("id".to_owned(), json!(10)),
            ("additional_window_ids".to_owned(), json!([1])),
            ("additionalScreenshotWindowIDs".to_owned(), json!([2])),
            ("disable_diff".to_owned(), json!(false)),
            ("disableDiff".to_owned(), json!(true)),
        ]);

        // Act
        let args =
            super::super::get_app_state::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            (
                args.window_id,
                args.additional_window_ids,
                args.disable_diff
            ),
            (Some(7), Some(vec![1]), Some(false))
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_get_app_state_serializes_canonical_keys_only()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("windowId".to_owned(), json!(7)),
            ("disableDiff".to_owned(), json!(true)),
            ("additionalScreenshotWindowIDs".to_owned(), json!([3, 4])),
        ]);
        let args =
            super::super::get_app_state::from_arguments(&arguments).map_err(io::Error::other)?;

        // Act
        let value = serde_json::to_value(&args)?;

        // Assert
        assert_eq!(value.get("window_id"), Some(&json!(7)));
        assert_eq!(value.get("disable_diff"), Some(&json!(true)));
        assert_eq!(value.get("additional_window_ids"), Some(&json!([3, 4])));
        assert_eq!(value.get("windowId"), None);
        assert_eq!(value.get("disableDiff"), None);
        assert_eq!(value.get("additionalScreenshotWindowIDs"), None);
        Ok(())
    }

    #[test]
    fn test_decode_arguments_get_window_accepts_id_alias() -> Result<(), Box<dyn std::error::Error>>
    {
        // Arrange
        let arguments = Map::from_iter([("id".to_owned(), json!(9))]);

        // Act
        let args =
            super::super::get_window::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!((args.app, args.pid, args.window_id), (None, None, 9));
        Ok(())
    }

    #[test]
    fn test_decode_arguments_get_window_prefers_canonical_window_id_over_aliases()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("window_id".to_owned(), json!(7)),
            ("windowId".to_owned(), json!(9)),
            ("id".to_owned(), json!(11)),
        ]);

        // Act
        let args =
            super::super::get_window::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(args.window_id, 7);
        Ok(())
    }

    #[test]
    fn test_decode_arguments_click_accepts_alias_keys() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("elementIndex".to_owned(), json!(3)),
            ("clickCount".to_owned(), json!(2)),
            ("mouseButton".to_owned(), json!("middle")),
            ("verifyAfter".to_owned(), json!(true)),
            ("allowForegroundFallback".to_owned(), json!(false)),
            ("screenshotId".to_owned(), json!("shot")),
            ("windowId".to_owned(), json!(5)),
        ]);

        // Act
        let args: super::super::click::Args =
            crate::tools::decode_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            (
                args.index,
                args.count,
                args.mouse_button,
                args.verify_after,
                args.allow_foreground_fallback,
                args.screenshot_id.as_deref(),
                args.window_id,
            ),
            (
                Some(3),
                Some(2),
                Some(super::super::click::Button::Middle),
                Some(true),
                Some(false),
                Some("shot"),
                Some(5),
            )
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_click_prefers_canonical_values_over_aliases()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("index".to_owned(), json!(3)),
            ("elementIndex".to_owned(), json!(4)),
            ("element_index".to_owned(), json!(5)),
            ("count".to_owned(), json!(2)),
            ("clickCount".to_owned(), json!(3)),
            ("mouse_button".to_owned(), json!("left")),
            ("mouseButton".to_owned(), json!("right")),
            ("window_id".to_owned(), json!(5)),
            ("windowId".to_owned(), json!(6)),
            ("id".to_owned(), json!(7)),
        ]);

        // Act
        let args: super::super::click::Args =
            crate::tools::decode_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            (args.index, args.count, args.mouse_button, args.window_id),
            (
                Some(3),
                Some(2),
                Some(super::super::click::Button::Left),
                Some(5)
            )
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_list_windows_accepts_window_id_alias()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("app".to_owned(), json!("Ada")),
            ("pid".to_owned(), json!(42)),
            ("windowId".to_owned(), json!(7)),
        ]);

        // Act
        let args =
            super::super::list_windows::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            args,
            super::super::list_windows::Args {
                app: Some("Ada".to_owned()),
                pid: Some(42),
            }
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_list_windows_rejects_bad_aliased_window_id() {
        // Arrange
        let arguments = Map::from_iter([("windowId".to_owned(), json!("7"))]);

        // Act
        let result = super::super::list_windows::from_arguments(&arguments);

        // Assert
        assert_eq!(
            result,
            Err(super::super::list_windows::ListWindowsError::InvalidArguments)
        );
    }

    #[test]
    fn test_decode_arguments_list_apps_accepts_alias_keys_with_canonical_flags()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("running_only".to_owned(), json!(true)),
            ("windowId".to_owned(), json!(7)),
            ("additionalScreenshotWindowIDs".to_owned(), json!([1])),
        ]);

        // Act
        let args =
            super::super::list_apps::Args::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            args,
            super::super::list_apps::Args {
                running_only: true,
                include_usage: false,
                sort_by_usage: false,
            }
        );
        Ok(())
    }

    #[test]
    fn test_decode_arguments_system_state_accepts_alias_keys()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::from_iter([
            ("app".to_owned(), json!("com.example.app")),
            ("pid".to_owned(), json!(42)),
            ("windowId".to_owned(), json!(7)),
            ("elementIndex".to_owned(), json!(1)),
        ]);

        // Act
        let args = crate::tools::system_state::subscribe_from_arguments(&arguments)
            .map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            args,
            crate::tools::system_state::SubscribeArgs {
                app: Some("com.example.app".to_owned()),
                pid: Some(42),
            }
        );
        Ok(())
    }
}

mod res {
    use super::*;

    #[test]
    fn res03_list_envelopes() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let app_success =
            serde_json::to_value(super::super::list_apps::Result::success(vec![entry]))?;
        let app_failure = serde_json::to_value(super::super::list_apps::Result::failure(
            "bad args: running_only must be a boolean",
        ))?;
        let windows_success =
            serde_json::to_value(super::super::list_windows::Result::success(Vec::new()))?;
        let windows_failure = serde_json::to_value(super::super::list_windows::Result::failure(
            "empty app filter",
        ))?;

        // Act / Assert
        assert_eq!(
            (app_success, app_failure, windows_success, windows_failure),
            (
                json!({
                    "ok": true,
                    "apps": [{
                        "name": "Ada",
                        "bundle_id": "com.example.ada",
                        "pid": 42,
                        "is_running": true,
                    }],
                }),
                json!({
                    "ok": false,
                    "apps": [],
                    "error": "bad args: running_only must be a boolean",
                }),
                json!({
                    "ok": true,
                    "windows": [],
                    "error": null,
                }),
                json!({
                    "ok": false,
                    "windows": [],
                    "error": "empty app filter",
                })
            )
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_success_returns_the_success_envelope()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        let args = super::super::list_apps::Args::default();

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_platform_error_returns_the_failure_envelope()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(true))
            .times(1)
            .returning(|_| Err(PlatformError::Unavailable));
        let args = super::super::list_apps::Args {
            running_only: true,
            include_usage: false,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": false,
                "apps": [],
                "error": "platform service unavailable",
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_args_from_arguments_defaults_all_flags_false()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = Map::new();

        // Act
        let args =
            super::super::list_apps::Args::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(args, super::super::list_apps::Args::default());
        Ok(())
    }

    #[test]
    fn test_list_apps_args_from_arguments_accepts_true_flags()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let arguments = boolean_args(Some(json!(true)), Some(json!(true)), Some(json!(true)));

        // Act
        let args =
            super::super::list_apps::Args::from_arguments(&arguments).map_err(io::Error::other)?;

        // Assert
        assert_eq!(
            args,
            super::super::list_apps::Args {
                running_only: true,
                include_usage: true,
                sort_by_usage: true,
            }
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_args_from_arguments_rejects_non_boolean_running_only() {
        // Arrange
        let arguments = boolean_args(Some(json!("yes")), None, None);

        // Act
        let result = super::super::list_apps::Args::from_arguments(&arguments);

        // Assert
        assert_eq!(result, Err(super::super::list_apps::ArgsError::RunningOnly));
    }

    #[test]
    fn test_list_apps_args_from_arguments_rejects_non_boolean_include_usage() {
        // Arrange
        let arguments = boolean_args(None, Some(json!(1)), None);

        // Act
        let result = super::super::list_apps::Args::from_arguments(&arguments);

        // Assert
        assert_eq!(
            result,
            Err(super::super::list_apps::ArgsError::IncludeUsage)
        );
    }

    #[test]
    fn test_list_apps_args_from_arguments_rejects_non_boolean_sort_by_usage() {
        // Arrange
        let arguments = boolean_args(None, None, Some(json!(null)));

        // Act
        let result = super::super::list_apps::Args::from_arguments(&arguments);

        // Assert
        assert_eq!(result, Err(super::super::list_apps::ArgsError::SortByUsage));
    }

    #[test]
    fn test_list_apps_args_deserialize_defaults_to_false() -> Result<(), Box<dyn std::error::Error>>
    {
        // Act
        let args: super::super::list_apps::Args = serde_json::from_value(json!({}))?;

        // Assert
        assert_eq!(args, super::super::list_apps::Args::default());
        Ok(())
    }

    fn usage_entry(name: &str, use_count: Option<i64>, last_used_date: Option<&str>) -> AppEntry {
        AppEntry::new(name, format!("com.example.{name}"), 0).with_usage(AppUsage {
            last_used_date: last_used_date.map(str::to_owned),
            use_count,
        })
    }

    #[test]
    fn test_list_apps_run_omitted_usage_never_reads_usage() -> Result<(), Box<dyn std::error::Error>>
    {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .never();

        // Act
        let result = super::super::list_apps::run(&apps, &super::super::list_apps::Args::default())
            .into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_include_usage_false_never_reads_usage()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .never();
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: false,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_sort_by_usage_without_include_usage_is_noop()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let bo = AppEntry::new("Bo", "com.example.bo", 0);
        let ada = AppEntry::new("Ada", "com.example.ada", 0);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![bo.clone(), ada.clone()]));
        apps.expect_app_usage().never();
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: false,
            sort_by_usage: true,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [
                    {
                        "name": "Bo",
                        "bundle_id": "com.example.bo",
                        "pid": 0,
                        "is_running": false,
                    },
                    {
                        "name": "Ada",
                        "bundle_id": "com.example.ada",
                        "pid": 0,
                        "is_running": false,
                    },
                ],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_include_usage_stamps_last_used_date_and_use_count()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
                    use_count: Some(7),
                })
            });
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: true,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                    "last_used_date": "2026-12-27T12:34:56Z",
                    "use_count": 7,
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_include_usage_missing_metadata_omits_keys()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| None);
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: true,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_include_usage_stamps_only_present_field()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let entry = AppEntry::new("Ada", "com.example.ada", 42);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![entry.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
                    use_count: None,
                })
            });
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: true,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [{
                    "name": "Ada",
                    "bundle_id": "com.example.ada",
                    "pid": 42,
                    "is_running": true,
                    "last_used_date": "2026-12-27T12:34:56Z",
                }],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_include_usage_queries_each_entry()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let ada = AppEntry::new("Ada", "com.example.ada", 0);
        let bo = AppEntry::new("Bo", "com.example.bo", 7);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(true))
            .times(1)
            .returning(move |_| Ok(vec![ada.clone(), bo.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: None,
                    use_count: Some(2),
                })
            });
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.bo"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: None,
                    use_count: Some(5),
                })
            });
        let args = super::super::list_apps::Args {
            running_only: true,
            include_usage: true,
            sort_by_usage: false,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [
                    {
                        "name": "Ada",
                        "bundle_id": "com.example.ada",
                        "pid": 0,
                        "is_running": false,
                        "use_count": 2,
                    },
                    {
                        "name": "Bo",
                        "bundle_id": "com.example.bo",
                        "pid": 7,
                        "is_running": true,
                        "use_count": 5,
                    },
                ],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_compare_usage_orders_use_count_descending() {
        // Arrange
        let high = usage_entry("High", Some(5), None);
        let low = usage_entry("Low", Some(1), None);

        // Act
        let ordered = (
            super::super::list_apps::compare_usage(&high, &low),
            super::super::list_apps::compare_usage(&low, &high),
        );

        // Assert
        assert_eq!(
            ordered,
            (std::cmp::Ordering::Less, std::cmp::Ordering::Greater)
        );
    }

    #[test]
    fn test_list_apps_compare_usage_orders_some_use_count_before_none() {
        // Arrange
        let counted = usage_entry("Counted", Some(1), Some("2020-01-01T00:00:00Z"));
        let date_only = usage_entry("DateOnly", None, Some("2026-12-27T12:34:56Z"));

        // Act
        let ordered = (
            super::super::list_apps::compare_usage(&counted, &date_only),
            super::super::list_apps::compare_usage(&date_only, &counted),
        );

        // Assert
        assert_eq!(
            ordered,
            (std::cmp::Ordering::Less, std::cmp::Ordering::Greater)
        );
    }

    #[test]
    fn test_list_apps_compare_usage_breaks_tie_on_last_used_date_descending() {
        // Arrange
        let newer = usage_entry("Newer", Some(3), Some("2026-12-27T12:34:56Z"));
        let older = usage_entry("Older", Some(3), Some("2025-01-01T00:00:00Z"));

        // Act
        let ordered = super::super::list_apps::compare_usage(&newer, &older);

        // Assert
        assert_eq!(ordered, std::cmp::Ordering::Less);
    }

    #[test]
    fn test_list_apps_compare_usage_dates_descending_when_use_count_absent() {
        // Arrange
        let newer = usage_entry("Newer", None, Some("2026-12-27T12:34:56Z"));
        let older = usage_entry("Older", None, Some("2025-01-01T00:00:00Z"));

        // Act
        let ordered = super::super::list_apps::compare_usage(&newer, &older);

        // Assert
        assert_eq!(ordered, std::cmp::Ordering::Less);
    }

    #[test]
    fn test_list_apps_compare_usage_orders_some_date_before_none() {
        // Arrange
        let dated = usage_entry("Dated", Some(3), Some("2025-01-01T00:00:00Z"));
        let undated = usage_entry("Undated", Some(3), None);

        // Act
        let ordered = (
            super::super::list_apps::compare_usage(&dated, &undated),
            super::super::list_apps::compare_usage(&undated, &dated),
        );

        // Assert
        assert_eq!(
            ordered,
            (std::cmp::Ordering::Less, std::cmp::Ordering::Greater)
        );
    }

    #[test]
    fn test_list_apps_compare_usage_orders_missing_metadata_after_present() {
        // Arrange
        let present = usage_entry("Present", None, Some("2025-01-01T00:00:00Z"));
        let missing = usage_entry("Missing", None, None);

        // Act
        let ordered = (
            super::super::list_apps::compare_usage(&present, &missing),
            super::super::list_apps::compare_usage(&missing, &present),
        );

        // Assert
        assert_eq!(
            ordered,
            (std::cmp::Ordering::Less, std::cmp::Ordering::Greater)
        );
    }

    #[test]
    fn test_list_apps_compare_usage_missing_metadata_both_returns_equal() {
        // Arrange
        let left = usage_entry("Left", None, None);
        let right = usage_entry("Right", None, None);

        // Act
        let ordered = super::super::list_apps::compare_usage(&left, &right);

        // Assert
        assert_eq!(ordered, std::cmp::Ordering::Equal);
    }

    #[test]
    fn test_list_apps_compare_usage_full_tie_returns_equal() {
        // Arrange
        let left = usage_entry("Left", Some(3), Some("2026-12-27T12:34:56Z"));
        let right = usage_entry("Right", Some(3), Some("2026-12-27T12:34:56Z"));

        // Act
        let ordered = super::super::list_apps::compare_usage(&left, &right);

        // Assert
        assert_eq!(ordered, std::cmp::Ordering::Equal);
    }

    #[test]
    fn test_list_apps_run_sort_by_usage_orders_usage_and_missing_last()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let ada = AppEntry::new("Ada", "com.example.ada", 0);
        let bo = AppEntry::new("Bo", "com.example.bo", 0);
        let cy = AppEntry::new("Cy", "com.example.cy", 0);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![ada.clone(), bo.clone(), cy.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: None,
                    use_count: Some(2),
                })
            });
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.bo"))
            .times(1)
            .returning(|_| None);
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.cy"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: None,
                    use_count: Some(5),
                })
            });
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: true,
            sort_by_usage: true,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [
                    {
                        "name": "Cy",
                        "bundle_id": "com.example.cy",
                        "pid": 0,
                        "is_running": false,
                        "use_count": 5,
                    },
                    {
                        "name": "Ada",
                        "bundle_id": "com.example.ada",
                        "pid": 0,
                        "is_running": false,
                        "use_count": 2,
                    },
                    {
                        "name": "Bo",
                        "bundle_id": "com.example.bo",
                        "pid": 0,
                        "is_running": false,
                    },
                ],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_apps_run_sort_by_usage_is_stable_on_full_tie()
    -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let bo = AppEntry::new("Bo", "com.example.bo", 0);
        let ada = AppEntry::new("Ada", "com.example.ada", 0);
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(false))
            .times(1)
            .returning(move |_| Ok(vec![bo.clone(), ada.clone()]));
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.bo"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
                    use_count: Some(3),
                })
            });
        apps.expect_app_usage()
            .with(mockall::predicate::eq("com.example.ada"))
            .times(1)
            .returning(|_| {
                Some(AppUsage {
                    last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
                    use_count: Some(3),
                })
            });
        let args = super::super::list_apps::Args {
            running_only: false,
            include_usage: true,
            sort_by_usage: true,
        };

        // Act
        let result = super::super::list_apps::run(&apps, &args).into_value();

        // Assert
        assert_eq!(
            result,
            json!({
                "ok": true,
                "apps": [
                    {
                        "name": "Bo",
                        "bundle_id": "com.example.bo",
                        "pid": 0,
                        "is_running": false,
                        "last_used_date": "2026-12-27T12:34:56Z",
                        "use_count": 3,
                    },
                    {
                        "name": "Ada",
                        "bundle_id": "com.example.ada",
                        "pid": 0,
                        "is_running": false,
                        "last_used_date": "2026-12-27T12:34:56Z",
                        "use_count": 3,
                    },
                ],
            })
        );
        Ok(())
    }

    #[test]
    fn test_list_windows_args_deserialize_keeps_optional_fields()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::list_windows::Args =
            serde_json::from_value(json!({"app": "Ada", "pid": 42}))?;

        // Assert
        assert_eq!(
            args,
            super::super::list_windows::Args {
                app: Some("Ada".to_owned()),
                pid: Some(42),
            }
        );
        Ok(())
    }

    #[test]
    fn test_launch_app_args_defaults_wait_and_timeout() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::launch_app::Args = serde_json::from_value(json!({"app": "Ada"}))?;

        // Assert
        assert_eq!(
            (args.app.as_str(), args.wait_for_window, args.timeout_ms),
            ("Ada", false, 5000)
        );
        Ok(())
    }

    #[test]
    fn test_get_app_state_args_defaults_mode_view_delivery_and_limit()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::get_app_state::Args = serde_json::from_value(json!({}))?;

        // Assert
        assert_eq!(
            (
                args.mode,
                args.view,
                args.node_delivery,
                args.limit,
                args.offset
            ),
            (
                super::super::get_app_state::Mode::Ax,
                super::super::get_app_state::View::Compact,
                super::super::get_app_state::NodeDelivery::Full,
                120,
                None
            )
        );
        Ok(())
    }

    #[test]
    fn test_get_app_state_args_deserializes_enums_and_rect()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::get_app_state::Args = serde_json::from_value(json!({
            "mode": "image",
            "view": "interactive",
            "node_delivery": "incremental",
            "screenshot_detail": "high",
            "additional_window_ids": [3, 4],
            "rect": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0},
            "offset": 5,
            "limit": 6,
            "snapshot_id": "snap",
            "ax_filter": "Ada",
            "disable_diff": true,
            "window_id": 7,
            "app": "com.example.ada",
            "pid": 42,
        }))?;

        // Assert
        assert_eq!(
            (
                args.mode,
                args.view,
                args.node_delivery,
                args.screenshot_detail,
                args.additional_window_ids,
                args.rect,
                args.offset,
            ),
            (
                super::super::get_app_state::Mode::Image,
                super::super::get_app_state::View::Interactive,
                super::super::get_app_state::NodeDelivery::Incremental,
                Some(super::super::get_app_state::ScreenshotDetail::High),
                Some(vec![3, 4]),
                Some(super::super::get_app_state::Rect {
                    x: 1.0,
                    y: 2.0,
                    width: 3.0,
                    height: 4.0,
                }),
                Some(5),
            )
        );
        assert_eq!(
            (
                args.limit,
                args.snapshot_id.as_deref(),
                args.ax_filter.as_deref(),
                args.disable_diff,
                args.window_id,
                args.app.as_deref(),
                args.pid,
            ),
            (
                6,
                Some("snap"),
                Some("Ada"),
                Some(true),
                Some(7),
                Some("com.example.ada"),
                Some(42),
            )
        );
        Ok(())
    }

    #[test]
    fn test_get_window_state_guard_rejects_only_screenshot_false_and_text_not_true() {
        // Arrange
        let cases = [
            (None, None, false),
            (None, Some(true), false),
            (None, Some(false), false),
            (Some(false), None, true),
            (Some(false), Some(false), true),
            (Some(false), Some(true), false),
            (Some(true), None, false),
            (Some(true), Some(false), false),
            (Some(true), Some(true), false),
        ];

        // Act
        let actual: Vec<bool> = cases
            .iter()
            .map(|(screenshot, text, _)| {
                super::super::get_window_state::Args {
                    include_screenshot: *screenshot,
                    include_text: *text,
                    ..Default::default()
                }
                .rejects()
            })
            .collect();
        let expected: Vec<bool> = cases.iter().map(|(_, _, reject)| *reject).collect();

        // Assert
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_get_window_state_args_deserializes_shared_types()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::get_window_state::Args = serde_json::from_value(json!({
            "app": "com.example.ada",
            "pid": 42,
            "window_id": 7,
            "include_screenshot": false,
            "include_text": true,
            "rect": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0},
            "screenshot_detail": "standard",
        }))?;

        // Assert
        assert_eq!(
            (
                args.app.as_deref(),
                args.pid,
                args.window_id,
                args.include_screenshot,
                args.include_text,
                args.rect,
                args.screenshot_detail
            ),
            (
                Some("com.example.ada"),
                Some(42),
                Some(7),
                Some(false),
                Some(true),
                Some(super::super::get_window_state::Rect {
                    x: 1.0,
                    y: 2.0,
                    width: 3.0,
                    height: 4.0,
                }),
                Some(super::super::get_window_state::ScreenshotDetail::Standard)
            )
        );
        Ok(())
    }

    #[test]
    fn test_get_window_args_requires_window_id() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::get_window::Args =
            serde_json::from_value(json!({"app": "Ada", "window_id": 9}))?;

        // Assert
        assert_eq!(
            (args.app.as_deref(), args.pid, args.window_id),
            (Some("Ada"), None, 9)
        );
        Ok(())
    }

    #[test]
    fn test_activate_window_args_defaults_all_absent() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::activate_window::Args = serde_json::from_value(json!({}))?;

        // Assert
        assert_eq!(args, super::super::activate_window::Args::default());
        Ok(())
    }

    #[test]
    fn test_click_args_defaults_hold_ms_and_keeps_optionals()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::click::Args = serde_json::from_value(json!({}))?;

        // Assert
        assert_eq!(
            (args.hold_ms, args.count, args.x, args.button, args.channel),
            (40, None, None, None, None)
        );
        Ok(())
    }

    #[test]
    fn test_click_args_deserializes_enums_and_numbers() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::click::Args = serde_json::from_value(json!({
            "x": 1.5,
            "y": 2.5,
            "index": 3,
            "app": "Ada",
            "pid": 4,
            "window_id": 5,
            "count": 2,
            "button": "right",
            "mouse_button": "middle",
            "channel": "skylight",
            "hold_ms": 10,
            "hover_ms": 20,
            "screenshot_id": "shot",
            "snapshot_id": "snap",
            "verify_after": true,
            "allow_foreground_fallback": false,
        }))?;

        // Assert
        assert_eq!(
            (
                args.x,
                args.y,
                args.index,
                args.count,
                args.button,
                args.mouse_button,
                args.channel,
                args.hold_ms,
                args.hover_ms,
                args.verify_after,
                args.allow_foreground_fallback
            ),
            (
                Some(1.5),
                Some(2.5),
                Some(3),
                Some(2),
                Some(super::super::click::Button::Right),
                Some(super::super::click::Button::Middle),
                Some(super::super::click::Channel::Skylight),
                10,
                Some(20),
                Some(true),
                Some(false)
            )
        );
        Ok(())
    }

    #[test]
    fn test_type_text_args_deserializes_required_text() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::type_text::Args = serde_json::from_value(json!({"text": "hello"}))?;

        // Assert
        assert_eq!(
            (
                args.text.as_str(),
                args.index,
                args.submit,
                args.clear,
                args.activate
            ),
            ("hello", None, None, None, None)
        );
        Ok(())
    }

    #[test]
    fn test_press_key_args_deserializes_required_keys() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::press_key::Args = serde_json::from_value(json!({"keys": "cmd+a"}))?;

        // Assert
        assert_eq!((args.keys.as_str(), args.activate), ("cmd+a", None));
        Ok(())
    }

    #[test]
    fn test_scroll_args_deserializes_direction_signs() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::scroll::Args =
            serde_json::from_value(json!({"page": 1, "dy": 3, "dx": 2}))?;

        // Assert
        assert_eq!((args.page, args.dy, args.dx), (Some(1), Some(3), Some(2)));
        Ok(())
    }

    #[test]
    fn test_set_value_args_deserializes_required_fields() -> Result<(), Box<dyn std::error::Error>>
    {
        // Act
        let args: super::super::set_value::Args =
            serde_json::from_value(json!({"index": 3, "value": "42"}))?;

        // Assert
        assert_eq!(
            (args.index, args.value.as_str(), args.autosubmit),
            (3, "42", None)
        );
        Ok(())
    }

    #[test]
    fn test_secondary_action_args_default_action_is_show_menu()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::secondary_action::Args =
            serde_json::from_value(json!({"index": 3}))?;

        // Assert
        assert_eq!((args.index, args.action.as_str()), (3, "AXShowMenu"));
        Ok(())
    }

    #[test]
    fn test_select_text_args_default_selection_is_text() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::select_text::Args = serde_json::from_value(json!({"index": 3}))?;

        // Assert
        assert_eq!(
            (args.index, args.selection, args.start, args.length),
            (3, super::super::select_text::Selection::Text, None, None)
        );
        Ok(())
    }

    #[test]
    fn test_drag_args_deserializes_required_corners() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::drag::Args = serde_json::from_value(json!({
            "from_x": 1.0,
            "from_y": 2.0,
            "to_x": 3.0,
            "to_y": 4.0,
        }))?;

        // Assert
        assert_eq!(
            (args.from_x, args.from_y, args.to_x, args.to_y),
            (1.0, 2.0, 3.0, 4.0)
        );
        Ok(())
    }

    #[test]
    fn test_paste_args_default_format_is_text() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::paste::Args = serde_json::from_value(json!({"text": "hi"}))?;

        // Assert
        assert_eq!(
            (args.text.as_str(), args.format),
            ("hi", super::super::paste::Format::Text)
        );
        Ok(())
    }

    #[test]
    fn test_drag_paths_args_deserializes_points_and_options()
    -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::drag_paths::Args = serde_json::from_value(json!({
            "paths": [{
                "points": [[1.0, 2.0], [3.0, 4.0]],
                "steps": 2,
                "hold_ms": 10,
                "step_ms": 5,
            }],
            "abort_if_cursor_in_window": false,
        }))?;

        // Assert
        assert_eq!(
            (
                args.paths.len(),
                args.paths.first().map(|path| path.points.len()),
                args.paths.first().and_then(|path| path.steps),
                args.abort_if_cursor_in_window
            ),
            (1, Some(2), Some(2), Some(false))
        );
        Ok(())
    }

    #[test]
    fn test_debug_tap_args_default_seconds_is_30() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let args: super::super::debug_tap::Args = serde_json::from_value(json!({}))?;

        // Assert
        assert_eq!((args.seconds, args.app, args.pid), (30.0, None, None));
        Ok(())
    }

    #[test]
    fn test_system_state_args_deserialize_their_fields() -> Result<(), Box<dyn std::error::Error>> {
        // Act
        let subscribe: super::super::system_state::SubscribeArgs =
            serde_json::from_value(json!({"app": "Ada", "pid": 7}))?;
        let get: super::super::system_state::GetArgs =
            serde_json::from_value(json!({"subscription_id": "sub-1"}))?;
        let unsubscribe: super::super::system_state::UnsubscribeArgs =
            serde_json::from_value(json!({"subscription_id": "sub-1"}))?;

        // Assert
        assert_eq!(
            (
                subscribe.app.as_deref(),
                subscribe.pid,
                get.subscription_id.as_str(),
                unsubscribe.subscription_id.as_str()
            ),
            (Some("Ada"), Some(7), "sub-1", "sub-1")
        );
        Ok(())
    }

    #[test]
    fn test_tool_tag_from_index_rejects_the_sentinel() {
        // Act
        let result = registry::ToolTag::from_index(registry::UNKNOWN_TOOL_SENTINEL);

        // Assert
        assert_eq!(result, None);
    }
}

mod control_panel_tests {
    use super::*;

    #[test]
    fn test_control_panel_open_matches_the_18_byte_literal() {
        // Arrange
        let literal = b"control_panel.open";

        // Act
        let length = control_panel::OPEN_LITERAL.len();

        // Assert
        assert_eq!(length, 18);
        assert_eq!(control_panel::OPEN_LITERAL.as_slice(), literal.as_slice());
        assert_eq!(control_panel::OPEN, "control_panel.open");
        assert!(control_panel::is_open(literal));
        assert_eq!(control_panel::open(literal), Some(control_panel::OK_REPLY));
        assert!(!control_panel::is_open(
            control_panel::OPEN_BU_LITERAL.as_slice()
        ));
        assert_eq!(
            control_panel::open(control_panel::OPEN_BU_LITERAL.as_slice()),
            None
        );
    }

    #[test]
    fn test_control_panel_open_bu_matches_the_21_byte_literal() {
        // Arrange
        let literal = b"control_panel.open_bu";

        // Act
        let length = control_panel::OPEN_BU_LITERAL.len();

        // Assert
        assert_eq!(length, 21);
        assert_eq!(
            control_panel::OPEN_BU_LITERAL.as_slice(),
            literal.as_slice()
        );
        assert_eq!(control_panel::OPEN_BU, "control_panel.open_bu");
        assert!(control_panel::is_open_bu(literal));
        assert_eq!(
            control_panel::open_bu(literal),
            Some(control_panel::OK_REPLY)
        );
        assert!(!control_panel::is_open_bu(
            control_panel::OPEN_LITERAL.as_slice()
        ));
        assert_eq!(
            control_panel::open_bu(control_panel::OPEN_LITERAL.as_slice()),
            None
        );
    }

    #[test]
    fn test_control_panel_ok_reply_is_the_json_ok_object() -> Result<(), Box<dyn std::error::Error>>
    {
        // Act
        let value: Value = serde_json::from_slice(control_panel::OK_REPLY)?;

        // Assert
        assert_eq!(value, json!({"ok": true}));
        Ok(())
    }
}

mod resolve_tests {
    use crate::platform::{AppEntry, MockProcessAndWindows};
    use crate::tools::resolve::{find_running_entry, resolve_pid};

    #[test]
    fn test_find_running_entry_ignores_non_positive_pids() {
        let entries = vec![AppEntry::new("Ada", "com.example.ada", 0)];

        assert!(find_running_entry(&entries, "com.example.ada").is_none());
        assert!(find_running_entry(&entries, "Ada").is_none());
    }

    #[test]
    fn test_resolve_pid_absent_app_and_pid_returns_frontmost() {
        let mut apps = MockProcessAndWindows::new();
        apps.expect_frontmost_pid().times(1).returning(|| Some(9));
        apps.expect_list_apps().times(0);

        let resolved = resolve_pid(&apps, None, None, false);

        assert_eq!(resolved, Ok(Some(9)));
    }

    #[test]
    fn test_resolve_pid_empty_app_returns_frontmost() {
        let mut apps = MockProcessAndWindows::new();
        apps.expect_frontmost_pid().times(1).returning(|| Some(11));
        apps.expect_list_apps().times(0);

        let resolved = resolve_pid(&apps, None, Some(""), true);

        assert_eq!(resolved, Ok(Some(11)));
    }

    #[test]
    fn test_resolve_pid_explicit_pid_wins_without_listing() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps().times(0);
        apps.expect_frontmost_pid().times(0);

        let resolved = resolve_pid(&apps, Some(42), Some("Ada"), true)?;

        assert_eq!(resolved, Some(42));
        Ok(())
    }

    #[test]
    fn test_resolve_pid_bundle_match_wins_over_name_match() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(mockall::predicate::eq(true))
            .times(1)
            .returning(|_| {
                Ok(vec![
                    AppEntry::new("Ada", "com.example.other", 11),
                    AppEntry::new("Other", "com.example.ada", 42),
                ])
            });

        let resolved = resolve_pid(&apps, None, Some("com.example.ada"), false)?;

        assert_eq!(resolved, Some(42));
        Ok(())
    }
}

#[test]
fn test_list_apps_args_error_message_returns_each_exact_text() {
    // Arrange / Act / Assert
    assert_eq!(
        super::list_apps::ArgsError::RunningOnly.message(),
        super::list_apps::ERROR_RUNNING_ONLY
    );
    assert_eq!(
        super::list_apps::ArgsError::IncludeUsage.message(),
        super::list_apps::ERROR_INCLUDE_USAGE
    );
    assert_eq!(
        super::list_apps::ArgsError::SortByUsage.message(),
        super::list_apps::ERROR_SORT_BY_USAGE
    );
}

#[test]
fn test_tools_borrowed_map_access_missing_value_returns_error() {
    // Arrange
    let map = Map::from_iter([("a".to_owned(), json!(1))]);
    let mut access = super::BorrowedMapAccess {
        iter: map.iter(),
        value: None,
    };

    // Act
    let result =
        serde::de::MapAccess::next_value_seed(&mut access, std::marker::PhantomData::<Value>);

    // Assert
    assert_eq!(
        result.err().map(|error| error.to_string()),
        Some("missing map value".to_owned())
    );
}
