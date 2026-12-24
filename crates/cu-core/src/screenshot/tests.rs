// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the screenshot types pinned by the 0.7.10 evidence.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::{BoundedScreenshot, ScreenshotDetail};

fn fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json");
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn field_summary(field: &Value) -> Option<(String, String, bool, String, String)> {
    Some((
        field.get("coding_key")?.as_str()?.to_owned(),
        field.get("type")?.as_str()?.to_owned(),
        field.get("optional")?.as_bool()?,
        field.get("offset")?.as_str()?.to_owned(),
        field.get("encoding")?.as_str()?.to_owned(),
    ))
}

#[test]
fn test_screenshot_bounded_screenshot_fixture_matches_field_layout()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let element = &fixture["observed"]["screenshots_element"];
    let keys: Vec<String> = element["coding_keys"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("screenshots_element.coding_keys"))?
        .iter()
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect();
    let fields: Vec<(String, String, bool, String, String)> = element["fields"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("screenshots_element.fields"))?
        .iter()
        .filter_map(field_summary)
        .collect();

    assert_eq!(element["type"], json!("ServiceIPC.BoundedScreenshot"));
    assert_eq!(element["element_field_count"], json!(11));
    assert_eq!(element["coding_keys_count"], json!(11));
    assert_eq!(
        keys,
        vec![
            "id",
            "window_id",
            "z_index",
            "origin_x",
            "origin_y",
            "width",
            "height",
            "screenshot_width",
            "screenshot_height",
            "image_base64",
            "screenshot_detail",
        ]
    );
    assert_eq!(
        fields,
        vec![
            (
                "id".to_owned(),
                "String".to_owned(),
                false,
                "0x00".to_owned(),
                "encode".to_owned(),
            ),
            (
                "window_id".to_owned(),
                "UInt32".to_owned(),
                false,
                "0x10".to_owned(),
                "encode".to_owned(),
            ),
            (
                "z_index".to_owned(),
                "Int".to_owned(),
                false,
                "0x18".to_owned(),
                "encode".to_owned(),
            ),
            (
                "origin_x".to_owned(),
                "Double".to_owned(),
                false,
                "0x20".to_owned(),
                "encode".to_owned(),
            ),
            (
                "origin_y".to_owned(),
                "Double".to_owned(),
                false,
                "0x28".to_owned(),
                "encode".to_owned(),
            ),
            (
                "width".to_owned(),
                "Double".to_owned(),
                false,
                "0x30".to_owned(),
                "encode".to_owned(),
            ),
            (
                "height".to_owned(),
                "Double".to_owned(),
                false,
                "0x38".to_owned(),
                "encode".to_owned(),
            ),
            (
                "screenshot_width".to_owned(),
                "Int".to_owned(),
                false,
                "0x40".to_owned(),
                "encode".to_owned(),
            ),
            (
                "screenshot_height".to_owned(),
                "Int".to_owned(),
                false,
                "0x48".to_owned(),
                "encode".to_owned(),
            ),
            (
                "image_base64".to_owned(),
                "String?".to_owned(),
                true,
                "0x50".to_owned(),
                "encodeIfPresent".to_owned(),
            ),
            (
                "screenshot_detail".to_owned(),
                "Screenshot.ScreenshotDetail?".to_owned(),
                true,
                "0x60".to_owned(),
                "encodeIfPresent".to_owned(),
            ),
        ]
    );
    Ok(())
}

#[test]
fn test_screenshot_bounded_screenshot_wire_shape_matches_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let keys: Vec<String> = fixture["observed"]["screenshots_element"]["coding_keys"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("screenshots_element.coding_keys"))?
        .iter()
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect();
    let bounded = BoundedScreenshot {
        id: "shot-a".to_owned(),
        window_id: 7,
        z_index: 3,
        origin_x: 10.5,
        origin_y: 20.5,
        width: 100.0,
        height: 80.0,
        screenshot_width: 200,
        screenshot_height: 160,
        image_base64: Some("QQ==".to_owned()),
        screenshot_detail: Some(ScreenshotDetail::High),
    };

    let value = serde_json::to_value(&bounded)?;
    let object = value
        .as_object()
        .ok_or_else(|| std::io::Error::other("BoundedScreenshot must encode as an object"))?;
    let mut actual_keys: Vec<String> = object.keys().cloned().collect();
    actual_keys.sort();
    let mut expected_keys = keys.clone();
    expected_keys.sort();

    assert_eq!(actual_keys, expected_keys);
    assert_eq!(value["window_id"], json!(7));
    assert_eq!(value["z_index"], json!(3));
    assert_eq!(value["screenshot_width"], json!(200));
    assert_eq!(value["screenshot_height"], json!(160));
    assert_eq!(value["image_base64"], json!("QQ=="));
    assert_eq!(value["screenshot_detail"], json!("high"));
    let decoded: BoundedScreenshot = serde_json::from_value(value)?;
    assert_eq!(decoded, bounded);

    let minimal = BoundedScreenshot {
        image_base64: None,
        screenshot_detail: None,
        ..bounded
    };
    let minimal_value = serde_json::to_value(&minimal)?;
    assert_eq!(minimal_value.get("image_base64"), None);
    assert_eq!(minimal_value.get("screenshot_detail"), None);
    assert_eq!(minimal_value.as_object().map(serde_json::Map::len), Some(9));
    Ok(())
}
