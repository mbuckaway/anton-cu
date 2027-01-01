// SPDX-License-Identifier: MIT

//! Unit tests for the pure observation renderer.

use super::{
    INTERACTIVE_VIEW_NOTE, NON_ACTIONABLE_LEAF_ROLES, NodePage, RenderError, RenderOptions, body,
    escape_line_breaks, filter_nodes, header, line_matches_filter, node_page,
    node_page_with_filter, render_app_state,
};
use crate::observation::bounds::MAX_DEPTH;
use crate::observation::snapshot::{
    ActiveSurfaceMetadata, AxNode, AxSnapshot, Bounds, ScreenshotDimensions, WindowInfo, WindowRole,
};
use crate::tools::get_app_state::View;

const SCREENSHOT_PIXEL_LEGEND: &str = "- coords: bbox `@x,y w×h` and click/scroll/drag x,y are screenshot pixels (origin = top-left of the screenshot)";
const WINDOW_POINT_LEGEND: &str = "- coords: bbox `@x,y w×h` are WINDOW-LOCAL POINTS, not screenshot pixels — do NOT feed to click/scroll/drag x,y (usage rules in the get_app_state description)";

fn render_options<'a>(
    bundle_id: Option<&'a str>,
    window_title: Option<&'a str>,
) -> RenderOptions<'a> {
    RenderOptions {
        bundle_id,
        window_title,
        ax_filter: None,
        view: View::Compact,
    }
}

mod ax {
    use std::cell::RefCell;
    use std::io;

    use serde_json::Value;

    use super::{
        NodePage, RenderError, RenderOptions, SCREENSHOT_PIXEL_LEGEND, WINDOW_POINT_LEGEND, header,
        node_page, render_app_state, render_options,
    };
    use crate::observation::snapshot::{
        ActiveSurfaceMetadata, AxNode, AxSnapshot, Bounds, ScreenshotDimensions, WindowInfo,
        WindowRole,
    };
    use crate::observation::truncation::{TruncationReason, TruncationReasons};
    use crate::tools::get_app_state::View;

    fn ax_fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
        let path = format!(
            "{}/../../fixtures/kimicu-0.7.10/ax/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }

    fn fixture_format_string(
        fixture: &Value,
        name: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let entries = fixture["observed"]["format_strings"]
            .as_array()
            .ok_or_else(|| io::Error::other("format_strings"))?;
        let entry = entries
            .iter()
            .find(|entry| entry["name"].as_str() == Some(name))
            .ok_or_else(|| io::Error::other(format!("missing format string {name}")))?;
        let text = entry["text"]
            .as_str()
            .ok_or_else(|| io::Error::other(format!("missing text for {name}")))?;
        let byte_length = entry["byte_length"]
            .as_u64()
            .ok_or_else(|| io::Error::other(format!("missing byte_length for {name}")))?;
        assert_eq!(text.len(), usize::try_from(byte_length)?);
        Ok(text.to_owned())
    }

    fn fixture_bounds(value: &Value) -> Result<Bounds, Box<dyn std::error::Error>> {
        Ok(Bounds {
            x: value["x"]
                .as_f64()
                .ok_or_else(|| io::Error::other("bounds.x"))?,
            y: value["y"]
                .as_f64()
                .ok_or_else(|| io::Error::other("bounds.y"))?,
            width: value["width"]
                .as_f64()
                .ok_or_else(|| io::Error::other("bounds.width"))?,
            height: value["height"]
                .as_f64()
                .ok_or_else(|| io::Error::other("bounds.height"))?,
        })
    }

    fn fixture_snapshot(raw: &Value) -> Result<AxSnapshot, Box<dyn std::error::Error>> {
        let active = &raw["active_surface"];
        let active_surface = ActiveSurfaceMetadata {
            kind: active["kind"]
                .as_str()
                .ok_or_else(|| io::Error::other("active_surface.kind"))?
                .to_owned(),
            title: active["title"].as_str().map(str::to_owned),
            parent_window_id: active["parent_window_id"]
                .as_u64()
                .map(u32::try_from)
                .transpose()?,
            is_modal: active["is_modal"]
                .as_bool()
                .ok_or_else(|| io::Error::other("active_surface.is_modal"))?,
        };
        let mut truncation_reasons = TruncationReasons::new();
        let raw_reasons = raw["truncation_reasons"]
            .as_array()
            .ok_or_else(|| io::Error::other("truncation_reasons"))?;
        for item in raw_reasons {
            let text = item
                .as_str()
                .ok_or_else(|| io::Error::other("truncation_reasons item"))?;
            let reason = TruncationReason::ALL
                .iter()
                .copied()
                .find(|reason| reason.as_str() == text)
                .ok_or_else(|| io::Error::other(format!("unknown reason {text}")))?;
            truncation_reasons.insert(reason);
        }
        let windows = raw["windows"]
            .as_array()
            .ok_or_else(|| io::Error::other("windows"))?
            .iter()
            .map(|window| -> Result<WindowInfo, Box<dyn std::error::Error>> {
                let role = match window["role"].as_str() {
                    Some("primary") => WindowRole::Primary,
                    Some("main") => WindowRole::Main,
                    Some("other") => WindowRole::Other,
                    _ => return Err(io::Error::other("window role").into()),
                };
                let frame = match &window["frame"] {
                    Value::Null => None,
                    frame => Some(fixture_bounds(frame)?),
                };
                Ok(WindowInfo {
                    window_id: u32::try_from(
                        window["window_id"]
                            .as_u64()
                            .ok_or_else(|| io::Error::other("window_id"))?,
                    )?,
                    title: window["title"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("window title"))?
                        .to_owned(),
                    role,
                    frame,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let screenshot = match &raw["screenshot"] {
            Value::Null => None,
            value => Some(ScreenshotDimensions {
                width: u32::try_from(
                    value["width"]
                        .as_u64()
                        .ok_or_else(|| io::Error::other("screenshot.width"))?,
                )?,
                height: u32::try_from(
                    value["height"]
                        .as_u64()
                        .ok_or_else(|| io::Error::other("screenshot.height"))?,
                )?,
            }),
        };
        let captured_bounds = match &raw["captured_bounds"] {
            Value::Null => None,
            value => Some(fixture_bounds(value)?),
        };
        let nodes = raw["nodes"]
            .as_array()
            .ok_or_else(|| io::Error::other("nodes"))?
            .iter()
            .map(|node| -> Result<AxNode, Box<dyn std::error::Error>> {
                Ok(AxNode {
                    index: node["index"].as_i64().unwrap_or_default(),
                    depth: usize::try_from(node["depth"].as_u64().unwrap_or_default())?,
                    description: node["description"].as_str().unwrap_or_default().to_owned(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(AxSnapshot {
            pid: i32::try_from(raw["pid"].as_i64().ok_or_else(|| io::Error::other("pid"))?)?,
            app: raw["app"]
                .as_str()
                .ok_or_else(|| io::Error::other("app"))?
                .to_owned(),
            node_count: nodes.len(),
            truncation_reasons,
            nodes,
            windows,
            primary_window_id: None,
            ax_host_window_id: None,
            elements: Vec::new(),
            is_electron: raw["is_electron"]
                .as_bool()
                .ok_or_else(|| io::Error::other("is_electron"))?,
            has_cef: raw["has_cef"]
                .as_bool()
                .ok_or_else(|| io::Error::other("has_cef"))?,
            element_count: usize::try_from(
                raw["element_count"]
                    .as_u64()
                    .ok_or_else(|| io::Error::other("element_count"))?,
            )?,
            active_surface,
            captured_bounds,
            screenshot,
            ..AxSnapshot::default()
        })
    }

    fn render_fixture_case(case: &Value) -> Result<String, Box<dyn std::error::Error>> {
        let input = &case["input"];
        let snapshot = fixture_snapshot(&input["snapshot"])?;
        let bundle_id = input["bundle_id"].as_str();
        let window_title = input["window_title"].as_str();
        Ok(render_app_state(
            &snapshot,
            RenderOptions {
                bundle_id,
                window_title,
                ax_filter: None,
                view: View::Compact,
            },
        ))
    }

    fn assert_render_fixture_case(case: &Value) -> Result<(), Box<dyn std::error::Error>> {
        let expected = case["expected"]
            .as_str()
            .ok_or_else(|| io::Error::other("expected"))?;
        let rendered = render_fixture_case(case)?;
        assert_eq!(rendered, expected);
        Ok(())
    }

    fn assert_node_page_fixture_case(
        snapshot: &AxSnapshot,
        case: &Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let name = case["name"]
            .as_str()
            .ok_or_else(|| io::Error::other("name"))?;
        let offset = case["offset"]
            .as_i64()
            .ok_or_else(|| io::Error::other("offset"))?;
        let limit = case["limit"]
            .as_i64()
            .ok_or_else(|| io::Error::other("limit"))?;
        let callback_lines = RefCell::new(Vec::new());
        let collect = |index: i64, line: &str| {
            callback_lines.borrow_mut().push((index, line.to_owned()));
        };
        let result = node_page(snapshot, NodePage { offset, limit }, Some(&collect));
        let expected_callback = match case.get("callback") {
            None => Vec::new(),
            Some(callback) => callback
                .as_array()
                .ok_or_else(|| io::Error::other("callback"))?
                .iter()
                .map(
                    |entry| -> Result<(i64, String), Box<dyn std::error::Error>> {
                        let pair = entry
                            .as_array()
                            .ok_or_else(|| io::Error::other("callback entry"))?;
                        let index = pair
                            .first()
                            .and_then(Value::as_i64)
                            .ok_or_else(|| io::Error::other("callback index"))?;
                        let line = pair
                            .get(1)
                            .and_then(Value::as_str)
                            .ok_or_else(|| io::Error::other("callback line"))?;
                        Ok((index, line.to_owned()))
                    },
                )
                .collect::<Result<Vec<_>, _>>()?,
        };
        match case["expected"].as_str() {
            Some(expected) => {
                assert_eq!(result, Ok(expected.to_owned()), "case {name}");
                assert_eq!(
                    callback_lines.borrow().as_slice(),
                    expected_callback,
                    "case {name}"
                );
            }
            None => {
                let expected_error = if offset < 0 {
                    RenderError::NegativeOffset
                } else {
                    RenderError::NegativeLimit
                };
                assert_eq!(result, Err(expected_error), "case {name}");
                assert_eq!(
                    callback_lines.borrow().as_slice(),
                    Vec::<(i64, String)>::new().as_slice(),
                    "case {name}"
                );
                let note = case["expected_error"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("expected_error"))?;
                assert!(note.contains("trap"));
            }
        }
        Ok(())
    }

    #[test]
    fn ax07_render_header() -> Result<(), Box<dyn std::error::Error>> {
        let mut snapshot = AxSnapshot {
            pid: 42,
            ..AxSnapshot::default()
        };
        snapshot.truncation_reasons = TruncationReasons::new();
        let with_title = render_app_state(
            &snapshot,
            render_options(Some("  com.example.app  "), Some("Notes")),
        );
        let without_title = render_app_state(&snapshot, render_options(None, None));
        let blank_bundle = render_app_state(&snapshot, render_options(Some("   "), Some("")));
        let fixture = ax_fixture("render-app-state.json")?;
        let cases = fixture["observed"]["cases"]
            .as_array()
            .ok_or_else(|| io::Error::other("cases"))?;
        let header_prefix = fixture_format_string(&fixture, "header_prefix")?;
        let app_fallback = fixture_format_string(&fixture, "app_fallback")?;
        let header_suffix = fixture_format_string(&fixture, "header_suffix")?;
        let app_prefix = fixture_format_string(&fixture, "app_prefix")?;
        let bundle_id_prefix = fixture_format_string(&fixture, "bundle_id_prefix")?;
        let pid_prefix = fixture_format_string(&fixture, "pid_prefix")?;
        let window_title_prefix = fixture_format_string(&fixture, "window_title_prefix")?;
        let first = cases
            .first()
            .ok_or_else(|| io::Error::other("first case"))?;
        let second = cases
            .get(1)
            .ok_or_else(|| io::Error::other("second case"))?;
        let first_expected = first["expected"]
            .as_str()
            .ok_or_else(|| io::Error::other("first expected"))?;
        let second_expected = second["expected"]
            .as_str()
            .ok_or_else(|| io::Error::other("second expected"))?;
        let first_rendered = render_fixture_case(first)?;
        let second_rendered = render_fixture_case(second)?;
        let first_prefix_len = first_expected
            .lines()
            .take_while(|line| !line.starts_with("- active_surface:"))
            .count();
        let second_prefix_len = second_expected
            .lines()
            .take_while(|line| !line.starts_with("- active_surface:"))
            .count();

        assert_eq!(header(None), "# App App State");
        assert_eq!(
            header(Some("  com.example.app \n")),
            "# com.example.app App State"
        );
        assert_eq!(header(Some("   \n")), "# App App State");
        assert_eq!(
            format!("{header_prefix}{app_fallback}{header_suffix}"),
            header(None)
        );
        assert_eq!(
            with_title.lines().take(5).collect::<Vec<&str>>(),
            vec![
                "# com.example.app App State",
                "- app: com.example.app",
                "- bundle_id:   com.example.app  ",
                "- pid: 42",
                "- window_title: Notes",
            ]
        );
        assert_eq!(
            without_title.lines().take(3).collect::<Vec<&str>>(),
            vec!["# App App State", "- app: App", "- pid: 42"]
        );
        assert_eq!(
            blank_bundle.lines().take(4).collect::<Vec<&str>>(),
            vec![
                "# App App State",
                "- app: App",
                "- bundle_id:    ",
                "- pid: 42",
            ]
        );
        assert_eq!(format!("{app_prefix}{app_fallback}"), "- app: App");
        assert_eq!(bundle_id_prefix, "- bundle_id: ");
        assert_eq!(pid_prefix, "- pid: ");
        assert_eq!(window_title_prefix, "- window_title: ");
        assert_eq!(
            first_rendered
                .lines()
                .take(first_prefix_len)
                .collect::<Vec<&str>>(),
            first_expected
                .lines()
                .take(first_prefix_len)
                .collect::<Vec<&str>>()
        );
        assert_eq!(
            second_rendered
                .lines()
                .take(second_prefix_len)
                .collect::<Vec<&str>>(),
            second_expected
                .lines()
                .take(second_prefix_len)
                .collect::<Vec<&str>>()
        );
        assert_eq!(second_rendered.lines().next(), Some("# App App State"));
        Ok(())
    }

    #[test]
    fn ax08_render_flags_bounds_windows() -> Result<(), Box<dyn std::error::Error>> {
        let mut reasons = TruncationReasons::new();
        reasons.insert(TruncationReason::TimeCap);
        reasons.insert(TruncationReason::ByteCap);
        let snapshot = AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            active_surface: ActiveSurfaceMetadata {
                kind: "AXWindow".to_owned(),
                title: Some("Main".to_owned()),
                parent_window_id: Some(7),
                is_modal: true,
            },
            element_count: 3,
            is_electron: true,
            has_cef: true,
            truncation_reasons: reasons,
            captured_bounds: Some(Bounds {
                x: -5.7,
                y: 0.9,
                width: 1280.0,
                height: 720.5,
            }),
            screenshot: Some(ScreenshotDimensions {
                width: 2560,
                height: 1440,
            }),
            windows: vec![
                WindowInfo {
                    window_id: 100,
                    title: "Notes".to_owned(),
                    role: WindowRole::Primary,
                    frame: Some(Bounds {
                        x: 10.9,
                        y: 20.2,
                        width: 800.7,
                        height: 600.4,
                    }),
                },
                WindowInfo {
                    window_id: 101,
                    title: String::new(),
                    role: WindowRole::Main,
                    frame: None,
                },
            ],
            ..AxSnapshot::default()
        };

        let output = render_app_state(
            &snapshot,
            render_options(Some("com.example.app"), Some("Notes")),
        );

        let expected = concat!(
            "# com.example.app App State\n",
            "- app: com.example.app\n",
            "- bundle_id: com.example.app\n",
            "- pid: 42\n",
            "- window_title: Notes\n",
            "- active_surface: AXWindow\n",
            "- active_surface_title: Main\n",
            "- parent_window_id: 7\n",
            "- is_modal: true\n",
            "- element_count: 3\n",
            "- is_electron: true\n",
            "- has_cef: true\n",
            "- truncated: true [time_cap, byte_cap]\n",
            "- captured_bounds: x=-5 y=0 w=1280 h=720 (screen points)\n",
            "- screenshot: 2560×1440 px\n",
            "- coords: bbox `@x,y w×h` and click/scroll/drag x,y are screenshot pixels (origin = top-left of the screenshot)\n",
            "- windows: 2 (tree scoped to primary; others via window_id)\n",
            "  - [primary] window_id=100 \"Notes\" @10,20 800×600\n",
            "  - [main] window_id=101 \"(untitled)\"\n",
            "```text\n",
            "```",
        );
        let fixture = ax_fixture("render-app-state.json")?;
        let cases = fixture["observed"]["cases"]
            .as_array()
            .ok_or_else(|| io::Error::other("cases"))?;
        assert_render_fixture_case(
            cases
                .first()
                .ok_or_else(|| io::Error::other("first case"))?,
        )?;
        assert_render_fixture_case(
            cases
                .get(1)
                .ok_or_else(|| io::Error::other("second case"))?,
        )?;
        let screenshot_none = fixture_format_string(&fixture, "screenshot_none_line")?;
        let window_legend = fixture_format_string(&fixture, "coords_window_legend")?;
        let screenshot_legend = fixture_format_string(&fixture, "coords_screenshot_legend")?;
        let windows_prefix = fixture_format_string(&fixture, "windows_prefix")?;
        let windows_suffix = fixture_format_string(&fixture, "windows_suffix")?;
        let first_rendered = render_fixture_case(
            cases
                .first()
                .ok_or_else(|| io::Error::other("first case"))?,
        )?;
        let second_rendered = render_fixture_case(
            cases
                .get(1)
                .ok_or_else(|| io::Error::other("second case"))?,
        )?;
        assert_eq!(output, expected);
        assert_eq!(SCREENSHOT_PIXEL_LEGEND.len(), 112);
        assert_eq!(WINDOW_POINT_LEGEND.len(), 161);
        assert_eq!(screenshot_none.len(), 40);
        assert_eq!(window_legend.len(), 161);
        assert_eq!(screenshot_legend.len(), 112);
        assert_eq!(window_legend, WINDOW_POINT_LEGEND);
        assert_eq!(screenshot_legend, SCREENSHOT_PIXEL_LEGEND);
        assert_eq!(
            format!("{windows_prefix}2{windows_suffix}"),
            "- windows: 2 (tree scoped to primary; others via window_id)"
        );
        assert!(first_rendered.contains(&screenshot_legend));
        assert!(second_rendered.contains(&window_legend));
        assert!(second_rendered.contains(&screenshot_none));
        Ok(())
    }

    #[test]
    fn ax09_render_node_page() -> Result<(), Box<dyn std::error::Error>> {
        let snapshot = AxSnapshot {
            nodes: vec![
                AxNode {
                    index: 10,
                    depth: 0,
                    description: "AXWindow Main".to_owned(),
                },
                AxNode {
                    index: 11,
                    depth: 1,
                    description: "AXButton \"Save\"".to_owned(),
                },
                AxNode {
                    index: 12,
                    depth: 2,
                    description: "a\nb\rc\u{000B}d\u{000C}e\u{0085}f\u{2028}g\u{2029}h".to_owned(),
                },
                AxNode {
                    index: 13,
                    depth: 1,
                    description: "last".to_owned(),
                },
            ],
            ..AxSnapshot::default()
        };
        let callback_lines = RefCell::new(Vec::new());
        let collect = |index: i64, line: &str| {
            callback_lines.borrow_mut().push((index, line.to_owned()));
        };
        let page = node_page(
            &snapshot,
            NodePage {
                offset: 0,
                limit: 2,
            },
            Some(&collect),
        );
        let escaped = node_page(
            &snapshot,
            NodePage {
                offset: 2,
                limit: 1,
            },
            None::<&fn(i64, &str)>,
        );
        let past_end = node_page(
            &snapshot,
            NodePage {
                offset: 4,
                limit: 10,
            },
            None::<&fn(i64, &str)>,
        );
        let zero_limit = node_page(
            &snapshot,
            NodePage {
                offset: 0,
                limit: 0,
            },
            None::<&fn(i64, &str)>,
        );
        let negative_offset = node_page(
            &snapshot,
            NodePage {
                offset: -1,
                limit: 1,
            },
            None::<&fn(i64, &str)>,
        );
        let negative_limit = node_page(
            &snapshot,
            NodePage {
                offset: 0,
                limit: -1,
            },
            None::<&fn(i64, &str)>,
        );
        let one_node = AxSnapshot {
            nodes: vec![AxNode {
                index: 1,
                depth: 0,
                description: "only".to_owned(),
            }],
            ..AxSnapshot::default()
        };
        let fenced = render_app_state(&one_node, render_options(None, None));

        assert_eq!(
            page,
            Ok("- AXWindow Main\n  - AXButton \"Save\"".to_owned())
        );
        assert_eq!(
            callback_lines.borrow().as_slice(),
            &[
                (10_i64, "- AXWindow Main".to_owned()),
                (11_i64, "  - AXButton \"Save\"".to_owned()),
            ]
        );
        let fixture = ax_fixture("render-node-page.json")?;
        let observed = &fixture["observed"];
        let cases = observed["cases"]
            .as_array()
            .ok_or_else(|| io::Error::other("cases"))?;
        let rules = &observed["rules"];
        let codepoints = rules["newline_class_codepoints"]
            .as_array()
            .ok_or_else(|| io::Error::other("newline_class_codepoints"))?;
        let indent_unit = fixture_format_string(&fixture, "indent_unit")?;
        let bullet_prefix = fixture_format_string(&fixture, "bullet_prefix")?;
        let line_join = fixture_format_string(&fixture, "line_join")?;
        let fence_open = fixture_format_string(&fixture, "fence_open")?;
        let fence_close = fixture_format_string(&fixture, "fence_close")?;
        let escape_sequence = fixture_format_string(&fixture, "escape_sequence")?;
        let escape_rule = rules["escape_rule"]
            .as_str()
            .ok_or_else(|| io::Error::other("escape_rule"))?;

        assert_eq!(
            escaped,
            Ok("    - a\\nb\\nc\\nd\\ne\\nf\\ng\\nh".to_owned())
        );
        assert_eq!(past_end, Ok(String::new()));
        assert_eq!(zero_limit, Ok(String::new()));
        assert_eq!(negative_offset, Err(RenderError::NegativeOffset));
        assert_eq!(negative_limit, Err(RenderError::NegativeLimit));
        assert!(fenced.ends_with("```text\n- only\n```"));
        let labels: Vec<&str> = codepoints.iter().filter_map(Value::as_str).collect();
        assert_eq!(
            labels,
            vec![
                "U+000A", "U+000D", "U+000B", "U+000C", "U+0085", "U+2028", "U+2029",
            ]
        );
        assert_eq!(indent_unit, "  ");
        assert_eq!(bullet_prefix, "- ");
        assert_eq!(line_join, "\n");
        assert_eq!(fence_open, "```text");
        assert_eq!(fence_close, "```");
        assert_eq!(escape_sequence, "\\n");
        assert!(escape_rule.contains("LF immediately after CR is skipped"));
        assert_eq!(cases.len(), 8);
        cases
            .iter()
            .try_for_each(|case| assert_node_page_fixture_case(&snapshot, case))?;
        Ok(())
    }
}

#[test]
fn test_render_header_trims_unicode_whitespace_and_falls_back() {
    assert_eq!(header(Some("\u{00A0}\u{2028}")), "# App App State");
    assert_eq!(header(Some(" \tApp\n")), "# App App State");
}

#[test]
fn test_render_escape_line_breaks_replaces_every_newline_class() {
    let input = "a\nb\rc\u{000B}d\u{000C}e\u{0085}f\u{2028}g\u{2029}h";
    let expected = "a\\nb\\nc\\nd\\ne\\nf\\ng\\nh";

    assert_eq!(escape_line_breaks(input), expected);
    assert_eq!(escape_line_breaks("plain text"), "plain text");
    assert_eq!(escape_line_breaks("a\r\nb"), "a\\nb");
    assert_eq!(escape_line_breaks("a\rb"), "a\\nb");
}

#[test]
fn test_render_body_without_screenshot_uses_window_bounds_and_point_legend() {
    let snapshot = AxSnapshot {
        pid: 7,
        app: "com.example.app".to_owned(),
        active_surface: ActiveSurfaceMetadata {
            kind: "AXDialog".to_owned(),
            title: None,
            parent_window_id: None,
            is_modal: false,
        },
        element_count: 1,
        is_electron: false,
        has_cef: false,
        captured_bounds: Some(Bounds {
            x: 1.9,
            y: 2.1,
            width: 3.5,
            height: 4.9,
        }),
        screenshot: None,
        ..AxSnapshot::default()
    };

    let output = render_app_state(&snapshot, render_options(Some("com.example.app"), None));

    let expected = concat!(
        "# com.example.app App State\n",
        "- app: com.example.app\n",
        "- bundle_id: com.example.app\n",
        "- pid: 7\n",
        "- active_surface: AXDialog\n",
        "- is_modal: false\n",
        "- element_count: 1\n",
        "- is_electron: false\n",
        "- truncated: false\n",
        "- window_bounds: x=1 y=2 w=3 h=4 (screen points)\n",
        "- screenshot: none — no image attached\n",
        "- coords: bbox `@x,y w×h` are WINDOW-LOCAL POINTS, not screenshot pixels — do NOT feed to click/scroll/drag x,y (usage rules in the get_app_state description)\n",
        "```text\n",
        "```",
    );
    assert_eq!(output, expected);
}

#[test]
fn test_render_body_with_screenshot_prints_dimensions_and_pixel_legend() {
    let snapshot = AxSnapshot {
        pid: 7,
        app: "com.example.app".to_owned(),
        captured_bounds: Some(Bounds {
            x: 1.0,
            y: 2.0,
            width: 320.0,
            height: 200.0,
        }),
        screenshot: Some(ScreenshotDimensions {
            width: 640,
            height: 400,
        }),
        ..AxSnapshot::default()
    };

    let output = render_app_state(&snapshot, render_options(Some("com.example.app"), None));

    assert!(output.contains("- captured_bounds: x=1 y=2 w=320 h=200 (screen points)\n"));
    assert!(output.contains("- screenshot: 640×400 px\n"));
    assert!(output.contains(SCREENSHOT_PIXEL_LEGEND));
    assert!(!output.contains("- screenshot: none — no image attached"));
}

#[test]
fn test_render_windows_block_is_omitted_below_two_windows_and_renders_other_role() {
    let single = AxSnapshot {
        windows: vec![WindowInfo {
            window_id: 1,
            title: "Only".to_owned(),
            role: WindowRole::Primary,
            frame: None,
        }],
        ..AxSnapshot::default()
    };
    let one_window = render_app_state(&single, render_options(None, None));
    let two_windows = AxSnapshot {
        windows: vec![
            WindowInfo {
                window_id: 1,
                title: "One".to_owned(),
                role: WindowRole::Primary,
                frame: None,
            },
            WindowInfo {
                window_id: 2,
                title: "Two".to_owned(),
                role: WindowRole::Other,
                frame: Some(Bounds {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 20.0,
                }),
            },
        ],
        ..AxSnapshot::default()
    };

    let output = render_app_state(&two_windows, render_options(None, None));

    assert!(!one_window.contains("- windows:"));
    assert_eq!(
        output
            .lines()
            .filter(|line| line.starts_with("  - ["))
            .collect::<Vec<&str>>(),
        vec![
            "  - [primary] window_id=1 \"One\"",
            "  - [other] window_id=2 \"Two\" @0,0 10×20",
        ]
    );
    assert_eq!(WindowRole::Primary.as_str(), "primary");
    assert_eq!(WindowRole::Main.as_str(), "main");
    assert_eq!(WindowRole::Other.as_str(), "other");
}

#[test]
fn test_render_identity_lines_skip_empty_bundle_title_and_surface_title() {
    let snapshot = AxSnapshot {
        active_surface: ActiveSurfaceMetadata {
            title: Some(String::new()),
            ..ActiveSurfaceMetadata::default()
        },
        ..AxSnapshot::default()
    };

    let output = render_app_state(&snapshot, render_options(Some(""), Some("")));

    assert_eq!(
        output.lines().take(3).collect::<Vec<&str>>(),
        vec!["# App App State", "- app: App", "- pid: 0"]
    );
    assert!(!output.contains("- bundle_id:"));
    assert!(!output.contains("- window_title:"));
    assert!(!output.contains("- active_surface_title:"));
}

#[test]
fn test_render_bounds_line_is_omitted_without_captured_bounds() {
    let snapshot = AxSnapshot::default();
    let output = render_app_state(&snapshot, render_options(None, None));

    assert!(!output.contains("captured_bounds"));
    assert!(!output.contains("window_bounds"));
    assert!(output.contains("- truncated: false"));
}

#[test]
fn test_render_body_matches_render_app_state_after_header() {
    let snapshot = AxSnapshot::default();
    let options = render_options(None, None);

    let lines = body(&snapshot, options);

    assert_eq!(
        render_app_state(&snapshot, options),
        format!("{}\n{}", header(None), lines.join("\n"))
    );
}

#[test]
fn test_render_error_display_is_exact() {
    assert_eq!(
        RenderError::NegativeOffset.to_string(),
        "offset must not be negative"
    );
    assert_eq!(
        RenderError::NegativeLimit.to_string(),
        "limit must not be negative"
    );
}

#[test]
fn test_render_node_page_offset_equal_count_is_empty() {
    let snapshot = AxSnapshot {
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: "only".to_owned(),
        }],
        ..AxSnapshot::default()
    };

    assert_eq!(
        node_page(
            &snapshot,
            NodePage {
                offset: 1,
                limit: 10,
            },
            None::<&fn(i64, &str)>,
        ),
        Ok(String::new())
    );
}

#[test]
fn test_render_node_page_clamps_corrupt_depth_to_max_depth() {
    let snapshot = AxSnapshot {
        nodes: vec![AxNode {
            index: 1,
            depth: usize::MAX,
            description: "deep".to_owned(),
        }],
        ..AxSnapshot::default()
    };

    let rendered = node_page(
        &snapshot,
        NodePage {
            offset: 0,
            limit: 1,
        },
        None::<&fn(i64, &str)>,
    );

    let expected = format!("{}- deep", "  ".repeat(MAX_DEPTH));
    assert_eq!(rendered, Ok(expected));
    assert_eq!(MAX_DEPTH, 63);
}

#[test]
fn test_render_app_state_clamps_corrupt_depth_to_max_depth() {
    let snapshot = AxSnapshot {
        nodes: vec![AxNode {
            index: 1,
            depth: usize::MAX,
            description: "deep".to_owned(),
        }],
        ..AxSnapshot::default()
    };

    let text = render_app_state(&snapshot, RenderOptions::default());
    let clamped = format!("{}- deep", "  ".repeat(MAX_DEPTH));
    let over_deep = format!("{}- deep", "  ".repeat(MAX_DEPTH + 1));

    assert!(text.contains(&clamped));
    assert!(!text.contains(&over_deep));
}

#[test]
fn test_render_app_state_ax_filter_keeps_matching_lines_case_insensitively() {
    let snapshot = AxSnapshot {
        nodes: vec![
            AxNode {
                index: 1,
                depth: 0,
                description: "AXButton Save".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 1,
                description: "AXStaticText Other".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    };
    let options = RenderOptions {
        ax_filter: Some("SAVE"),
        ..RenderOptions::default()
    };

    let text = render_app_state(&snapshot, options);

    assert!(text.contains("- AXButton Save"));
    assert!(!text.contains("AXStaticText Other"));
    assert!(text.contains("# App App State"));
    assert!(text.ends_with("```text\n- AXButton Save\n```"));
}

#[test]
fn test_render_line_matches_filter_empty_needle_returns_true() {
    assert!(line_matches_filter("line", Some("")));
}

#[test]
fn test_render_app_state_ax_filter_matches_multibyte_text_and_rejects_longer_needle() {
    let snapshot = AxSnapshot {
        nodes: vec![
            AxNode {
                index: 1,
                depth: 0,
                description: "AXButton 保存".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 0,
                description: "AXButton Cancel".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    };
    let matched = render_app_state(
        &snapshot,
        RenderOptions {
            ax_filter: Some("button 保存"),
            ..RenderOptions::default()
        },
    );
    let longer = render_app_state(
        &snapshot,
        RenderOptions {
            ax_filter: Some("AXButton 保存 button"),
            ..RenderOptions::default()
        },
    );

    assert!(matched.contains("- AXButton 保存"));
    assert!(!matched.contains("AXButton Cancel"));
    assert!(!longer.contains("- AXButton 保存"));
}

#[test]
fn test_render_app_state_ax_filter_blank_matches_no_filter() {
    let snapshot = AxSnapshot {
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: "AXButton Save".to_owned(),
        }],
        ..AxSnapshot::default()
    };
    let unfiltered = render_app_state(&snapshot, RenderOptions::default());
    let blank = render_app_state(
        &snapshot,
        RenderOptions {
            ax_filter: Some("   "),
            ..RenderOptions::default()
        },
    );

    assert_eq!(blank, unfiltered);
}

#[test]
fn test_render_app_state_interactive_view_adds_note_and_compact_omits() {
    let snapshot = AxSnapshot::default();
    let compact = render_app_state(
        &snapshot,
        RenderOptions {
            view: View::Compact,
            ..RenderOptions::default()
        },
    );
    let interactive = render_app_state(
        &snapshot,
        RenderOptions {
            view: View::Interactive,
            ..RenderOptions::default()
        },
    );

    assert!(!compact.contains(INTERACTIVE_VIEW_NOTE));
    assert_eq!(INTERACTIVE_VIEW_NOTE.len(), 108);
    assert!(interactive.contains(INTERACTIVE_VIEW_NOTE));
    assert!(interactive.ends_with(&format!("{INTERACTIVE_VIEW_NOTE}\n```text\n```")));
}

#[test]
fn test_render_app_state_interactive_view_excludes_non_actionable_leaf_roles() {
    let snapshot = AxSnapshot {
        nodes: vec![
            AxNode {
                index: 0,
                depth: 0,
                description: "AXWindow \"Main\"".to_owned(),
            },
            AxNode {
                index: 1,
                depth: 1,
                description: "AXGroup \"Wrapper\"".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 2,
                description: "AXButton \"Save\"".to_owned(),
            },
            AxNode {
                index: 3,
                depth: 1,
                description: "AXStaticText \"Status\"".to_owned(),
            },
            AxNode {
                index: 4,
                depth: 1,
                description: "AXGroup \"Container\"".to_owned(),
            },
            AxNode {
                index: 5,
                depth: 2,
                description: "AXImage \"Logo\"".to_owned(),
            },
            AxNode {
                index: 6,
                depth: 1,
                description: "AXGroup".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    };
    let compact = render_app_state(&snapshot, RenderOptions::default());
    let interactive = render_app_state(
        &snapshot,
        RenderOptions {
            view: View::Interactive,
            ..RenderOptions::default()
        },
    );

    assert_eq!(
        NON_ACTIONABLE_LEAF_ROLES,
        [
            "AXStaticText",
            "AXImage",
            "AXLayoutArea",
            "AXWebArea",
            "AXWindow",
            "AXApplication",
            "AXMenuBar",
            "AXMenu",
            "AXGroup",
        ]
    );
    assert!(compact.contains("- AXStaticText \"Status\""));
    assert!(compact.contains("- AXImage \"Logo\""));
    assert!(compact.contains("- AXGroup\n"));
    assert!(compact.contains("- AXWindow \"Main\""));
    assert!(interactive.contains("- AXButton \"Save\""));
    // A container role with children is retained; its leaf AXImage child and
    // the leaf AXStaticText are excluded in interactive mode.
    assert!(interactive.contains("- AXGroup \"Wrapper\""));
    assert!(interactive.contains("- AXGroup \"Container\""));
    assert!(!interactive.contains("- AXStaticText"));
    assert!(!interactive.contains("- AXImage"));
    assert!(interactive.contains("- AXWindow \"Main\""));
    assert!(!interactive.contains("- AXGroup\n"));
}

#[test]
fn test_render_app_state_ax_filter_ignores_combining_marks() {
    let snapshot = AxSnapshot {
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: "AXButton Café".to_owned(),
        }],
        ..AxSnapshot::default()
    };

    let text = render_app_state(
        &snapshot,
        RenderOptions {
            ax_filter: Some("Cafe\u{0301}"),
            ..RenderOptions::default()
        },
    );

    assert!(text.contains("- AXButton Café"));
}

#[test]
fn test_render_app_state_ax_filter_is_diacritic_insensitive() {
    let snapshot = AxSnapshot {
        nodes: vec![
            AxNode {
                index: 1,
                depth: 0,
                description: "AXButton Café".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 0,
                description: "AXButton Cancel".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    };

    let text = render_app_state(
        &snapshot,
        RenderOptions {
            ax_filter: Some("CAFE"),
            ..RenderOptions::default()
        },
    );

    assert!(text.contains("- AXButton Café"));
    assert!(!text.contains("AXButton Cancel"));
}

#[test]
fn test_render_filter_nodes_matches_text_filter_rule() {
    let nodes = vec![
        AxNode {
            index: 1,
            depth: 0,
            description: "AXButton Café".to_owned(),
        },
        AxNode {
            index: 2,
            depth: 0,
            description: "AXButton Cancel".to_owned(),
        },
    ];

    let filtered = filter_nodes(&nodes, Some("  cafe  "));
    let unfiltered = filter_nodes(&nodes, Some("   "));

    assert_eq!(filtered, vec![nodes[0].clone()]);
    assert_eq!(unfiltered, nodes);
}

#[test]
fn test_render_node_page_with_filter_applies_filter_after_page_selection() {
    let snapshot = AxSnapshot {
        nodes: vec![
            AxNode {
                index: 1,
                depth: 0,
                description: "AXButton Save".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 0,
                description: "AXStaticText Other".to_owned(),
            },
            AxNode {
                index: 3,
                depth: 0,
                description: "AXButton Save".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    };
    let page = NodePage {
        offset: 0,
        limit: 2,
    };

    let filtered = node_page_with_filter(&snapshot, page, Some("save"), None::<&fn(i64, &str)>);
    let omitted_by_limit = node_page_with_filter(
        &snapshot,
        NodePage {
            offset: 0,
            limit: 1,
        },
        Some("Other"),
        None::<&fn(i64, &str)>,
    );

    assert_eq!(filtered, Ok("- AXButton Save".to_owned()));
    assert_eq!(omitted_by_limit, Ok(String::new()));
}

#[test]
fn test_render_fold_latin_diacritic_maps_every_letter_family() {
    // Arrange / Act
    let mapped = [
        super::fold_latin_diacritic('á'),
        super::fold_latin_diacritic('ç'),
        super::fold_latin_diacritic('ď'),
        super::fold_latin_diacritic('é'),
        super::fold_latin_diacritic('ğ'),
        super::fold_latin_diacritic('ĥ'),
        super::fold_latin_diacritic('í'),
        super::fold_latin_diacritic('ĵ'),
        super::fold_latin_diacritic('ķ'),
        super::fold_latin_diacritic('ł'),
        super::fold_latin_diacritic('ñ'),
        super::fold_latin_diacritic('ö'),
        super::fold_latin_diacritic('ř'),
        super::fold_latin_diacritic('š'),
        super::fold_latin_diacritic('ť'),
        super::fold_latin_diacritic('ü'),
        super::fold_latin_diacritic('ŵ'),
        super::fold_latin_diacritic('ý'),
        super::fold_latin_diacritic('ž'),
        super::fold_latin_diacritic('x'),
    ];

    // Assert
    assert_eq!(
        mapped,
        [
            'a', 'c', 'd', 'e', 'g', 'h', 'i', 'j', 'k', 'l', 'n', 'o', 'r', 's', 't', 'u', 'w',
            'y', 'z', 'x'
        ]
    );
}
