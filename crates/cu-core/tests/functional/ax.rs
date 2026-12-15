// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the observation store, renderer and paging contracts.

use std::io;
use std::time::Duration;

use cu_core::observation::page::{
    PAGE_LEASE_TTL_SECONDS, PageArgError, PageError, PageLease, PageReadContext, read_page,
    validate_page_args,
};
use cu_core::observation::render::{NodePage, RenderError, node_page};
use cu_core::observation::snapshot::store::{ObservedSnapshotStore, SnapshotPublish};
use cu_core::observation::snapshot::{ActionTarget, AxNode, AxSnapshot};
use cu_core::tools::get_app_state::{
    Args, LIMIT_DEFAULT, LIMIT_MAX, LIMIT_MIN, OFFSET_MAX, OFFSET_MIN, from_arguments,
};
use serde_json::{Map, Value, json};

fn ax_fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/ax/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn fixture_string<'a>(
    fixture: &'a Value,
    name: &str,
) -> Result<(&'a str, usize), Box<dyn std::error::Error>> {
    let entries = fixture["strings"]
        .as_array()
        .ok_or_else(|| io::Error::other("strings"))?;
    let entry = entries
        .iter()
        .find(|entry| entry["name"].as_str() == Some(name))
        .ok_or_else(|| io::Error::other(format!("missing fixture string {name}")))?;
    let text = entry["text"]
        .as_str()
        .ok_or_else(|| io::Error::other(format!("missing text for {name}")))?;
    let byte_length = entry["byte_length"]
        .as_u64()
        .ok_or_else(|| io::Error::other(format!("missing byte_length for {name}")))?;
    Ok((text, usize::try_from(byte_length)?))
}

fn snapshot_with_node(pid: i32, app: &str, description: &str) -> AxSnapshot {
    AxSnapshot {
        pid,
        app: app.to_owned(),
        node_count: 1,
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: description.to_owned(),
        }],
        ..AxSnapshot::default()
    }
}

fn page_lease(pid: i32, id: &str) -> PageLease {
    PageLease {
        pid,
        id: id.to_owned(),
        filter: String::new(),
        bundle: "com.example.app".to_owned(),
        app_selector: None,
        started_at: 5.0,
    }
}

fn paging_snapshot(pid: i32) -> AxSnapshot {
    AxSnapshot {
        pid,
        app: "com.example.app".to_owned(),
        node_count: 2,
        primary_window_id: Some(7),
        nodes: vec![
            AxNode {
                index: 1,
                depth: 0,
                description: "first".to_owned(),
            },
            AxNode {
                index: 2,
                depth: 1,
                description: "second".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    }
}

fn paging_lease(id: &str) -> PageLease {
    PageLease {
        pid: 42,
        id: id.to_owned(),
        filter: "Filter".to_owned(),
        bundle: "com.example.app".to_owned(),
        app_selector: Some("Safari".to_owned()),
        started_at: 100.0,
    }
}

fn paging_args(id: &str) -> Args {
    Args {
        ax_filter: Some("Filter".to_owned()),
        snapshot_id: Some(id.to_owned()),
        ..Args::default()
    }
}

fn read_context<'a>(pid: Option<i32>, args: &'a Args, now: f64) -> PageReadContext<'a> {
    PageReadContext { pid, args, now }
}

#[test]
fn ax11_snapshot_store_pinning() {
    let mut store = ObservedSnapshotStore::new();
    let first_id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "first"),
        captured_at: Duration::ZERO,
    });
    let updated_id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::from_secs(1),
    });
    let other_id = store.publish(SnapshotPublish {
        pid: 7,
        snapshot: snapshot_with_node(7, "com.other.app", "other"),
        captured_at: Duration::from_secs(2),
    });
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(updated_id.clone()),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));

    let pinned = store.snapshot(42);
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some("foreign".to_owned()),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));
    let mismatch = store.snapshot(42);
    store.set_action_target(Some(ActionTarget {
        pid: 7,
        observed_id: Some(updated_id.clone()),
        snapshot: snapshot_with_node(7, "com.other.app", "pinned"),
    }));
    let other_pid = store.snapshot(42);
    let missing = store.snapshot(99);

    assert_eq!(first_id.len(), 36);
    assert_ne!(first_id, updated_id);
    assert_ne!(updated_id, other_id);
    assert_eq!(store.entry(42).and_then(|entry| entry.id), Some(updated_id));
    assert_eq!(
        pinned.and_then(|value| value.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "pinned".to_owned(),
        })
    );
    assert_eq!(
        mismatch.and_then(|value| value.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "latest".to_owned(),
        })
    );
    assert_eq!(
        other_pid.and_then(|value| value.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "latest".to_owned(),
        })
    );
    assert_eq!(missing, None);
}

#[test]
fn ax13_publish_invalidate() {
    let mut store = ObservedSnapshotStore::new();
    store.set_page_lease(Some(page_lease(42, "page-1")));
    store.invalidate(42);
    let cleared_before = store.needs_observation(42);

    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::from_secs(7),
    });
    let published = (
        store.entry(42).and_then(|entry| entry.id),
        store.captured_at(42),
        store.page_lease().cloned(),
        store.needs_observation(42),
    );
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(id.clone()),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));
    store.invalidate(42);

    assert!(cu_core::uds::is_uuid(&id));
    assert_eq!(
        published,
        (Some(id), Some(Duration::from_secs(7)), None, false,)
    );
    assert!(cleared_before);
    assert_eq!(
        (
            store.entry(42),
            store.captured_at(42),
            store.snapshot(42),
            store.action_target(),
            store.needs_observation(42),
        ),
        (None, None, None, None, true)
    );
}

#[test]
fn ax14_page_lease_order() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: paging_snapshot(42),
        captured_at: Duration::from_secs(5),
    });
    let good_args = paging_args(&id);
    let mut good_lease = paging_lease(&id);
    let success = read_page(
        &store,
        &mut good_lease,
        read_context(Some(42), &good_args, 110.0),
    );

    let mut empty_id_lease = paging_lease(&id);
    empty_id_lease.id.clear();
    let empty_id = read_page(
        &store,
        &mut empty_id_lease,
        read_context(Some(42), &good_args, 110.0),
    );
    let mut wrong_pid_lease = paging_lease(&id);
    let wrong_pid = read_page(
        &store,
        &mut wrong_pid_lease,
        read_context(Some(7), &good_args, 110.0),
    );
    let mut wrong_snapshot_lease = paging_lease(&id);
    let wrong_snapshot = read_page(
        &store,
        &mut wrong_snapshot_lease,
        read_context(Some(42), &paging_args("wrong"), 110.0),
    );
    let mut wrong_entry_lease = paging_lease("foreign");
    let wrong_entry = read_page(
        &store,
        &mut wrong_entry_lease,
        read_context(Some(42), &paging_args("foreign"), 110.0),
    );

    let mut app_lease = paging_lease(&id);
    let app_args = Args {
        app: Some("Other".to_owned()),
        ..paging_args(&id)
    };
    let app_before_ttl = read_page(
        &store,
        &mut app_lease,
        read_context(Some(42), &app_args, 200.0),
    );
    assert_eq!(
        (app_before_ttl, app_lease.id.as_str()),
        (Err(PageError::AppSelector), id.as_str())
    );

    let mut ttl_lease = paging_lease(&id);
    let window_args = Args {
        window_id: Some(99),
        ..paging_args(&id)
    };
    let ttl_before_window = read_page(
        &store,
        &mut ttl_lease,
        read_context(Some(42), &window_args, 160.0),
    );
    let after_expiry = read_page(
        &store,
        &mut ttl_lease,
        read_context(Some(42), &good_args, 160.0),
    );
    let after_expiry_zeroed = ttl_lease.clone();

    let mut window_lease = paging_lease(&id);
    let filter_and_offset = Args {
        ax_filter: Some("Other".to_owned()),
        offset: Some(99),
        window_id: Some(99),
        ..paging_args(&id)
    };
    let window_before_filter = read_page(
        &store,
        &mut window_lease,
        read_context(Some(42), &filter_and_offset, 110.0),
    );
    let mut filter_lease = paging_lease(&id);
    let filter_offset_args = Args {
        ax_filter: Some("Other".to_owned()),
        offset: Some(99),
        ..paging_args(&id)
    };
    let filter_before_offset = read_page(
        &store,
        &mut filter_lease,
        read_context(Some(42), &filter_offset_args, 110.0),
    );
    let mut offset_lease = paging_lease(&id);
    let offset_args = Args {
        offset: Some(3),
        ..paging_args(&id)
    };
    let offset_bound = read_page(
        &store,
        &mut offset_lease,
        read_context(Some(42), &offset_args, 110.0),
    );
    let mut at_end_lease = paging_lease(&id);
    let at_end_args = Args {
        offset: Some(2),
        ..paging_args(&id)
    };
    let at_end = read_page(
        &store,
        &mut at_end_lease,
        read_context(Some(42), &at_end_args, 110.0),
    );

    assert_eq!(
        success.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(empty_id, Err(PageError::Stale));
    assert_eq!(wrong_pid, Err(PageError::Stale));
    assert_eq!(wrong_snapshot, Err(PageError::Stale));
    assert_eq!(wrong_entry, Err(PageError::Stale));
    assert_eq!(ttl_before_window, Err(PageError::Expired));
    assert_eq!(after_expiry, Err(PageError::Stale));
    assert_eq!(after_expiry_zeroed, PageLease::default());
    assert_eq!(window_before_filter, Err(PageError::OtherWindow));
    assert_eq!(filter_before_offset, Err(PageError::FilterDiffers));
    assert_eq!(offset_bound, Err(PageError::OffsetExceeds));
    assert_eq!(
        at_end.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
}

#[test]
fn ax15_page_failure_strings() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("page-failure-strings.json")?;
    let observed = &fixture["observed"];
    let stale = fixture_string(&fixture, "stale_or_foreign_binding")?;
    let expired = fixture_string(&fixture, "expired_after_60_seconds")?;
    let other_window = fixture_string(&fixture, "other_window")?;
    let filter_differs = fixture_string(&fixture, "ax_filter_differs")?;
    let offset_exceeds = fixture_string(&fixture, "offset_exceeds_node_count")?;
    let app_selector = fixture_string(&fixture, "other_app_selector")?;
    let checks = fixture["check_order"]
        .as_array()
        .ok_or_else(|| io::Error::other("check_order"))?;
    let steps: Vec<(u64, Value)> = checks
        .iter()
        .map(|check| {
            (
                check["step"].as_u64().unwrap_or_default(),
                check["failure"].clone(),
            )
        })
        .collect();

    // Act / Assert
    assert_eq!(PageError::Stale.message(), stale.0);
    assert_eq!(PageError::Expired.message(), expired.0);
    assert_eq!(PageError::OtherWindow.message(), other_window.0);
    assert_eq!(PageError::FilterDiffers.message(), filter_differs.0);
    assert_eq!(PageError::OffsetExceeds.message(), offset_exceeds.0);
    assert_eq!(PageError::AppSelector.message(), app_selector.0);
    assert_eq!(
        (
            stale.0.len(),
            expired.0.len(),
            other_window.0.len(),
            filter_differs.0.len(),
            offset_exceeds.0.len(),
            app_selector.0.len(),
        ),
        (85, 54, 70, 88, 35, 88)
    );
    assert_eq!(
        (
            stale.1,
            expired.1,
            other_window.1,
            filter_differs.1,
            offset_exceeds.1,
            app_selector.1,
        ),
        (85, 54, 70, 88, 35, 88)
    );
    assert_eq!(
        steps,
        vec![
            (1, json!("stale_or_foreign_binding")),
            (2, json!("stale_or_foreign_binding")),
            (3, json!("other_app_selector")),
            (4, json!("expired_after_60_seconds")),
            (5, json!("other_window")),
            (6, json!("ax_filter_differs")),
            (7, json!("offset_exceeds_node_count")),
            (8, Value::Null),
        ]
    );
    assert_eq!(observed["ttl_seconds"].as_f64(), Some(60.0));
    assert_eq!(
        observed["ttl_float64_hex"].as_str(),
        Some("0x404e000000000000")
    );
    assert_eq!(PAGE_LEASE_TTL_SECONDS, 60.0);
    Ok(())
}

#[test]
fn ax16_page_limit_validation() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("readpage-limit.json")?;
    let observed = &fixture["observed"];
    let request = &observed["request_validation"];
    let read_page_observed = &observed["read_page"];
    let render = &observed["render_node_page"];
    let limit_0 = Args {
        limit: 0,
        pid: Some(42),
        ..Args::default()
    };
    let limit_negative = Args {
        limit: -1,
        pid: Some(42),
        ..Args::default()
    };
    let limit_one = Args {
        limit: LIMIT_MIN,
        pid: Some(42),
        ..Args::default()
    };
    let limit_max = Args {
        limit: LIMIT_MAX,
        pid: Some(42),
        ..Args::default()
    };
    let limit_high = Args {
        limit: LIMIT_MAX + 1,
        pid: Some(42),
        ..Args::default()
    };
    let offset_high = Args {
        offset: Some(OFFSET_MAX + 1),
        snapshot_id: Some("id".to_owned()),
        pid: Some(42),
        ..Args::default()
    };
    let offset_negative = Args {
        offset: Some(OFFSET_MIN - 1),
        snapshot_id: Some("id".to_owned()),
        pid: Some(42),
        ..Args::default()
    };
    let default_args = from_arguments(&Map::new())?;
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: paging_snapshot(42),
        captured_at: Duration::from_secs(5),
    });
    let mut lease_zero = paging_lease(&id);
    let mut lease_high = paging_lease(&id);
    let args_zero = Args {
        limit: 0,
        ..paging_args(&id)
    };
    let args_high = Args {
        limit: 5000,
        ..paging_args(&id)
    };
    let snapshot = paging_snapshot(42);
    let empty_page = node_page(
        &snapshot,
        NodePage {
            offset: 0,
            limit: 0,
        },
        None::<&fn(i64, &str)>,
    );
    let past_end = node_page(
        &snapshot,
        NodePage {
            offset: 2,
            limit: 10,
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

    // Act
    let page_zero = read_page(
        &store,
        &mut lease_zero,
        read_context(Some(42), &args_zero, 110.0),
    );
    let page_high = read_page(
        &store,
        &mut lease_high,
        read_context(Some(42), &args_high, 110.0),
    );

    // Assert
    assert_eq!(request["limit_range"]["min"], json!(LIMIT_MIN));
    assert_eq!(request["limit_range"]["max"], json!(LIMIT_MAX));
    assert_eq!(request["limit_range"]["default"], json!(LIMIT_DEFAULT));
    assert_eq!(request["schema_default_limit"], json!(LIMIT_DEFAULT));
    assert_eq!(request["offset_range"]["min"], json!(OFFSET_MIN));
    assert_eq!(request["offset_range"]["max"], json!(OFFSET_MAX));
    assert_eq!(
        request["limit_error"]["text"].as_str(),
        Some(PageArgError::LimitOutOfRange.message())
    );
    assert_eq!(PageArgError::LimitOutOfRange.message().len(), 32);
    assert_eq!(
        request["offset_error"]["text"].as_str(),
        Some(PageArgError::OffsetOutOfRange.message())
    );
    assert_eq!(PageArgError::OffsetOutOfRange.message().len(), 33);
    assert!(
        request["behavior"]
            .as_str()
            .is_some_and(|text| text.contains("0, negatives and >1000 fall through"))
    );
    assert_eq!(
        validate_page_args(&limit_0),
        Err(PageArgError::LimitOutOfRange)
    );
    assert_eq!(
        validate_page_args(&limit_negative),
        Err(PageArgError::LimitOutOfRange)
    );
    assert_eq!(validate_page_args(&limit_one), Ok(()));
    assert_eq!(validate_page_args(&limit_max), Ok(()));
    assert_eq!(
        validate_page_args(&limit_high),
        Err(PageArgError::LimitOutOfRange)
    );
    assert_eq!(
        validate_page_args(&offset_high),
        Err(PageArgError::OffsetOutOfRange)
    );
    assert_eq!(
        validate_page_args(&offset_negative),
        Err(PageArgError::OffsetOutOfRange)
    );
    assert_eq!(default_args.limit, LIMIT_DEFAULT);
    assert_eq!(validate_page_args(&default_args), Ok(()));
    assert_eq!(read_page_observed["reads_limit_field"], json!(false));
    assert_eq!(
        read_page_observed["limit_access_instructions"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    assert_eq!(
        page_zero.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(
        page_high.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(empty_page, Ok(String::new()));
    assert_eq!(past_end, Ok(String::new()));
    assert_eq!(negative_offset, Err(RenderError::NegativeOffset));
    assert_eq!(negative_limit, Err(RenderError::NegativeLimit));
    assert_eq!(render["nodes_offset"], json!("0x50"));
    assert!(
        render["behavior"]
            .as_str()
            .is_some_and(|text| text.contains("limit == 0 returns empty string"))
    );
    assert!(
        render["behavior"]
            .as_str()
            .is_some_and(|text| text.contains("negative offset/limit trap"))
    );
    Ok(())
}
