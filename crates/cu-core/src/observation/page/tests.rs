// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the page lease, paging validation order and page args.

use std::time::Duration;

use super::{
    PAGE_LEASE_TTL_SECONDS, PageArgError, PageError, PageLease, PageReadContext, read_page,
    validate_page_args,
};
use crate::observation::snapshot::store::{ObservedSnapshotStore, SnapshotPublish};
use crate::observation::snapshot::{AxNode, AxSnapshot};
use crate::tools::get_app_state::{Args, LIMIT_DEFAULT, Mode};

fn snapshot(pid: i32, app: &str) -> AxSnapshot {
    AxSnapshot {
        pid,
        app: app.to_owned(),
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

fn published_store() -> (ObservedSnapshotStore, String) {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot(42, "com.example.app"),
        captured_at: Duration::from_secs(10),
    });
    (store, id)
}

fn lease(id: &str) -> PageLease {
    PageLease {
        pid: 42,
        id: id.to_owned(),
        filter: "Filter".to_owned(),
        bundle: "com.example.app".to_owned(),
        app_selector: Some("Safari".to_owned()),
        started_at: 100.0,
    }
}

fn args(id: &str) -> Args {
    Args {
        ax_filter: Some("Filter".to_owned()),
        snapshot_id: Some(id.to_owned()),
        ..Args::default()
    }
}

fn context<'a>(pid: Option<i32>, args: &'a Args, now: f64) -> PageReadContext<'a> {
    PageReadContext { pid, args, now }
}

mod ax {
    use super::{args, context, lease, published_store};
    use crate::observation::binding::{
        BindingContext, BindingError, IndexedAction, STALE_BINDING_ERROR, deliver_indexed_action,
    };
    use crate::observation::page::{
        PageArgError, PageError, PageLease, read_page, validate_page_args,
    };
    use crate::observation::snapshot::{ActionTarget, AxNode, AxSnapshot};
    use crate::platform::{AppId, InputEvent, MockInput};
    use crate::tools::get_app_state::{Args, Mode};

    #[test]
    fn ax17_binding_and_page_args() {
        let offset_without_id = Args {
            offset: Some(1),
            pid: Some(42),
            ..Args::default()
        };
        let offset_out_of_range = Args {
            offset: Some(4001),
            snapshot_id: Some("id".to_owned()),
            pid: Some(42),
            ..Args::default()
        };
        let limit_out_of_range = Args {
            limit: 0,
            pid: Some(42),
            ..Args::default()
        };
        let mode_not_ax = Args {
            limit: 50,
            mode: Mode::Image,
            pid: Some(42),
            ..Args::default()
        };
        let missing_target = Args {
            offset: Some(0),
            ..Args::default()
        };
        let (mut store, id) = published_store();
        let mut page_lease = lease(&id);
        let good_args = args(&id);
        let event = InputEvent::Click { x: 1, y: 2 };
        let foreign_action = IndexedAction {
            pid: 42,
            app: None,
            snapshot_id: Some("foreign".to_owned()),
            index: 1,
            screenshot_id: None,
            window_id: None,
            event,
        };
        let mut refuse_input = MockInput::new();
        refuse_input
            .expect_post_event()
            .with(
                mockall::predicate::eq(AppId::new("com.example.app")),
                mockall::predicate::eq(event),
            )
            .times(0)
            .returning(|_, _| Ok(()));
        let foreign_context = BindingContext {
            store: &store,
            lease: None,
            now: 110.0,
        };
        let foreign = deliver_indexed_action(&foreign_context, &foreign_action, &refuse_input);

        let expired_lease = PageLease {
            pid: 42,
            id: id.clone(),
            filter: String::new(),
            bundle: "com.example.app".to_owned(),
            app_selector: None,
            started_at: 10.0,
        };
        let expired_action = IndexedAction {
            snapshot_id: Some(id.clone()),
            ..foreign_action.clone()
        };
        let mut expired_input = MockInput::new();
        expired_input
            .expect_post_event()
            .with(
                mockall::predicate::eq(AppId::new("com.example.app")),
                mockall::predicate::eq(event),
            )
            .times(0)
            .returning(|_, _| Ok(()));
        let expired_context = BindingContext {
            store: &store,
            lease: Some(&expired_lease),
            now: 70.0,
        };
        let expired = deliver_indexed_action(&expired_context, &expired_action, &expired_input);

        store.set_action_target(Some(ActionTarget {
            pid: 42,
            observed_id: Some(id.clone()),
            snapshot: AxSnapshot {
                pid: 42,
                app: "com.example.app".to_owned(),
                nodes: vec![AxNode {
                    index: 1,
                    depth: 0,
                    description: "pinned".to_owned(),
                }],
                ..AxSnapshot::default()
            },
        }));
        let valid_action = IndexedAction {
            snapshot_id: Some(id.clone()),
            ..foreign_action.clone()
        };
        let mut accept_input = MockInput::new();
        accept_input
            .expect_post_event()
            .with(
                mockall::predicate::eq(AppId::new("com.example.app")),
                mockall::predicate::eq(event),
            )
            .times(1)
            .returning(|_, _| Ok(()));
        let valid_context = BindingContext {
            store: &store,
            lease: None,
            now: 110.0,
        };
        let valid = deliver_indexed_action(&valid_context, &valid_action, &accept_input);

        assert_eq!(
            validate_page_args(&offset_without_id),
            Err(PageArgError::OffsetRequiresSnapshotId)
        );
        assert_eq!(
            validate_page_args(&offset_out_of_range),
            Err(PageArgError::OffsetOutOfRange)
        );
        assert_eq!(
            validate_page_args(&limit_out_of_range),
            Err(PageArgError::LimitOutOfRange)
        );
        assert_eq!(
            validate_page_args(&mode_not_ax),
            Err(PageArgError::ModeNotAx)
        );
        assert_eq!(
            validate_page_args(&missing_target),
            Err(PageArgError::MissingTarget)
        );
        assert_eq!(
            read_page(
                &store,
                &mut page_lease,
                context(Some(42), &good_args, 110.0)
            )
            .map(|page| page.bundle),
            Ok("com.example.app".to_owned())
        );
        assert_eq!(
            read_page(&store, &mut page_lease, context(Some(7), &good_args, 110.0)),
            Err(PageError::Stale)
        );
        assert_eq!(foreign, Err(BindingError::Stale));
        assert_eq!(STALE_BINDING_ERROR.len(), 120);
        assert_eq!(expired, Err(BindingError::Stale));
        assert_eq!(
            valid.map(|target| target.node.description),
            Ok("pinned".to_owned())
        );
    }
}

#[test]
fn test_page_lease_is_active_window_boundaries() {
    let value = lease("id");

    assert_eq!(
        (
            value.is_active(99.999),
            value.is_active(100.0),
            value.is_active(159.999),
            value.is_active(160.0),
            value.is_active(f64::NAN),
        ),
        (false, true, true, false, false)
    );
    assert_eq!(PAGE_LEASE_TTL_SECONDS, 60.0);
}

#[test]
fn test_page_lease_is_empty_and_clear_zeroes_every_field() {
    let empty = PageLease::default();
    let mut value = lease("id");

    value.clear();

    assert_eq!((empty.is_empty(), lease("id").is_empty()), (true, false));
    assert_eq!(value, empty);
}

#[test]
fn test_page_read_page_empty_lease_id_returns_stale() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    page_lease.id.clear();
    let page_args = args(&id);

    let result = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &page_args, 110.0),
    );

    assert_eq!(result, Err(PageError::Stale));
}

#[test]
fn test_page_read_page_pid_mismatch_returns_stale_and_none_passes() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let page_args = args(&id);

    let mismatch = read_page(&store, &mut page_lease, context(Some(7), &page_args, 110.0));
    let none = read_page(&store, &mut page_lease, context(None, &page_args, 110.0));

    assert_eq!(mismatch, Err(PageError::Stale));
    assert_eq!(none.map(|page| page.entry.id), Ok(Some(id)));
}

#[test]
fn test_page_read_page_missing_or_wrong_snapshot_id_returns_stale() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let missing = Args {
        ax_filter: Some("Filter".to_owned()),
        ..Args::default()
    };
    let wrong = args("wrong");

    let missing_result = read_page(&store, &mut page_lease, context(Some(42), &missing, 110.0));
    let wrong_result = read_page(&store, &mut page_lease, context(Some(42), &wrong, 110.0));

    assert_eq!(missing_result, Err(PageError::Stale));
    assert_eq!(wrong_result, Err(PageError::Stale));
}

#[test]
fn test_page_read_page_missing_entry_or_entry_id_mismatch_returns_stale() {
    let empty_store = ObservedSnapshotStore::new();
    let (store, id) = published_store();
    let mut empty_lease = lease(&id);
    let missing_entry = read_page(
        &empty_store,
        &mut empty_lease,
        context(Some(42), &args(&id), 110.0),
    );
    let mut mismatched_lease = lease("other-id");
    let mismatched_entry = read_page(
        &store,
        &mut mismatched_lease,
        context(Some(42), &args("other-id"), 110.0),
    );

    assert_eq!(missing_entry, Err(PageError::Stale));
    assert_eq!(mismatched_entry, Err(PageError::Stale));
}

#[test]
fn test_page_read_page_app_selector_matches_bundle_selector_or_skips() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let bundle_args = Args {
        app: Some(" com.example.app ".to_owned()),
        ..args(&id)
    };
    let selector_args = Args {
        app: Some(" Safari ".to_owned()),
        ..args(&id)
    };
    let mismatch_args = Args {
        app: Some("Mail".to_owned()),
        ..args(&id)
    };
    let empty_args = Args {
        app: Some(String::new()),
        ..args(&id)
    };

    let bundle = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &bundle_args, 110.0),
    );
    let selector = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &selector_args, 110.0),
    );
    let mismatch = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &mismatch_args, 110.0),
    );
    let empty = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &empty_args, 110.0),
    );

    assert_eq!(
        bundle.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(
        selector.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(mismatch, Err(PageError::AppSelector));
    assert_eq!(
        empty.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
}

#[test]
fn test_page_read_page_selector_absent_falls_back_to_bundle_only() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    page_lease.app_selector = None;
    let selector_args = Args {
        app: Some("Safari".to_owned()),
        ..args(&id)
    };
    let bundle_args = Args {
        app: Some("com.example.app".to_owned()),
        ..args(&id)
    };

    let selector = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &selector_args, 110.0),
    );
    let bundle = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &bundle_args, 110.0),
    );

    assert_eq!(selector, Err(PageError::AppSelector));
    assert_eq!(
        bundle.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
}

#[test]
fn test_page_read_page_expiry_zeroes_lease_and_next_call_is_stale() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let page_args = args(&id);

    let expired = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &page_args, 160.0),
    );
    let zeroed = page_lease.clone();
    let next = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &page_args, 160.0),
    );

    assert_eq!(expired, Err(PageError::Expired));
    assert_eq!(zeroed, PageLease::default());
    assert_eq!(next, Err(PageError::Stale));
}

#[test]
fn test_page_read_page_negative_age_expires_and_zeroes_lease() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);

    let result = read_page(&store, &mut page_lease, context(Some(42), &args(&id), 99.0));

    assert_eq!(result, Err(PageError::Expired));
    assert_eq!(page_lease, PageLease::default());
}

#[test]
fn test_page_read_page_exactly_zero_age_is_valid() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);

    let result = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &args(&id), 100.0),
    );

    assert_eq!(
        result.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
}

#[test]
fn test_page_read_page_window_binding_checks_primary_window() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let match_args = Args {
        window_id: Some(7),
        ..args(&id)
    };
    let mismatch_args = Args {
        window_id: Some(99),
        ..args(&id)
    };
    let mut no_primary_store = ObservedSnapshotStore::new();
    let no_primary_id = no_primary_store.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    let mut no_primary_lease = lease(&no_primary_id);
    let no_primary_args = Args {
        window_id: Some(7),
        ..args(&no_primary_id)
    };

    let matched = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &match_args, 110.0),
    );
    let mismatched = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &mismatch_args, 110.0),
    );
    let absent = read_page(
        &no_primary_store,
        &mut no_primary_lease,
        context(Some(42), &no_primary_args, 110.0),
    );

    assert_eq!(
        matched.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(mismatched, Err(PageError::OtherWindow));
    assert_eq!(absent, Err(PageError::OtherWindow));
}

#[test]
fn test_page_read_page_filter_trim_matches_and_mismatch_fails() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let trimmed = Args {
        ax_filter: Some(" Filter ".to_owned()),
        ..args(&id)
    };
    let mismatch = Args {
        ax_filter: Some("Other".to_owned()),
        ..args(&id)
    };
    let missing = Args {
        ax_filter: None,
        ..args(&id)
    };

    let matched = read_page(&store, &mut page_lease, context(Some(42), &trimmed, 110.0));
    let differed = read_page(&store, &mut page_lease, context(Some(42), &mismatch, 110.0));
    let absent = read_page(&store, &mut page_lease, context(Some(42), &missing, 110.0));

    assert_eq!(
        matched.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(differed, Err(PageError::FilterDiffers));
    assert_eq!(absent, Err(PageError::FilterDiffers));
}

#[test]
fn test_page_read_page_empty_lease_filter_accepts_absent_filter() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    page_lease.filter.clear();
    let no_filter_args = Args {
        ax_filter: None,
        ..args(&id)
    };

    let result = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &no_filter_args, 110.0),
    );

    assert_eq!(
        result.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
}

#[test]
fn test_page_read_page_offset_bound_allows_count_and_rejects_negative_or_more() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let at_end = Args {
        offset: Some(2),
        ..args(&id)
    };
    let past_end = Args {
        offset: Some(3),
        ..args(&id)
    };
    let negative = Args {
        offset: Some(-1),
        ..args(&id)
    };

    let allowed = read_page(&store, &mut page_lease, context(Some(42), &at_end, 110.0));
    let beyond = read_page(&store, &mut page_lease, context(Some(42), &past_end, 110.0));
    let below = read_page(&store, &mut page_lease, context(Some(42), &negative, 110.0));

    assert_eq!(
        allowed.map(|page| page.bundle),
        Ok("com.example.app".to_owned())
    );
    assert_eq!(beyond, Err(PageError::OffsetExceeds));
    assert_eq!(below, Err(PageError::OffsetExceeds));
}

#[test]
fn test_page_read_page_ignores_limit_and_returns_bundle() {
    let (store, id) = published_store();
    let mut page_lease = lease(&id);
    let page_args = Args {
        limit: 0,
        ..args(&id)
    };

    let result = read_page(
        &store,
        &mut page_lease,
        context(Some(42), &page_args, 110.0),
    );

    assert_eq!(
        result.map(|page| (page.entry.id, page.bundle)),
        Ok((Some(id), "com.example.app".to_owned()))
    );
}

#[test]
fn test_page_read_page_first_failing_step_determines_error() {
    let (store, id) = published_store();
    let mut app_and_expired_lease = lease(&id);
    let app_args = Args {
        app: Some("Other".to_owned()),
        ..args(&id)
    };
    let app_and_expired = read_page(
        &store,
        &mut app_and_expired_lease,
        context(Some(42), &app_args, 200.0),
    );
    let mut expired_and_window_lease = lease(&id);
    let window_args = Args {
        window_id: Some(99),
        ..args(&id)
    };
    let expired_and_window = read_page(
        &store,
        &mut expired_and_window_lease,
        context(Some(42), &window_args, 160.0),
    );
    let mut window_and_filter_lease = lease(&id);
    let filter_and_offset = Args {
        ax_filter: Some("Other".to_owned()),
        offset: Some(99),
        window_id: Some(99),
        ..args(&id)
    };
    let window_and_filter = read_page(
        &store,
        &mut window_and_filter_lease,
        context(Some(42), &filter_and_offset, 110.0),
    );
    let mut filter_and_offset_lease = lease(&id);
    let filter_offset_without_window = Args {
        ax_filter: Some("Other".to_owned()),
        offset: Some(99),
        ..args(&id)
    };
    let filter_before_offset = read_page(
        &store,
        &mut filter_and_offset_lease,
        context(Some(42), &filter_offset_without_window, 110.0),
    );

    assert_eq!(app_and_expired, Err(PageError::AppSelector));
    assert_eq!(app_and_expired_lease.id, id);
    assert_eq!(expired_and_window, Err(PageError::Expired));
    assert_eq!(expired_and_window_lease, PageLease::default());
    assert_eq!(window_and_filter, Err(PageError::OtherWindow));
    assert_eq!(filter_before_offset, Err(PageError::FilterDiffers));
}

#[test]
fn test_page_error_messages_are_the_six_exact_strings() {
    let errors = [
        PageError::Stale,
        PageError::Expired,
        PageError::OtherWindow,
        PageError::FilterDiffers,
        PageError::OffsetExceeds,
        PageError::AppSelector,
    ];
    let messages = errors.map(PageError::message);
    let displayed = errors.map(|error| error.to_string());

    let expected = [
        "paginated snapshot_id is stale or belongs to another app/context; start a new AX page",
        "AX pages expired after 60 seconds; start a new AX page",
        "AX page belongs to another window; start a new AX page for that window",
        "ax_filter differs from the saved AX page; repeat the original filter or start a new page",
        "offset exceeds the saved node_count",
        "AX page belongs to another app selector; repeat the original app or use the returned pid",
    ];
    assert_eq!(messages, expected);
    assert_eq!(displayed, expected.map(str::to_owned));
    assert_eq!(expected.map(str::len), [85, 54, 70, 88, 35, 88]);
}

#[test]
fn test_page_arg_error_messages_are_exact() {
    let errors = [
        PageArgError::EmptySnapshotId,
        PageArgError::OffsetOutOfRange,
        PageArgError::LimitOutOfRange,
        PageArgError::OffsetRequiresSnapshotId,
        PageArgError::ModeNotAx,
        PageArgError::MissingTarget,
    ];
    let displayed = errors.map(|error| error.to_string());
    let expected = [
        "snapshot_id must be a non-empty string",
        "offset must be between 0 and 4000",
        "limit must be between 1 and 1000",
        "nonzero offset requires the paginated snapshot_id; start with offset=0",
        "AX pagination requires mode=ax",
        "AX pagination requires an explicit app or pid",
    ];

    assert_eq!(displayed, expected.map(str::to_owned));
}

#[test]
fn test_page_validate_page_args_default_is_accepted() {
    assert_eq!(validate_page_args(&Args::default()), Ok(()));
    assert_eq!(LIMIT_DEFAULT, 120);
}

#[test]
fn test_page_validate_page_args_snapshot_id_empty_is_rejected() {
    let value = Args {
        snapshot_id: Some(String::new()),
        ..Args::default()
    };

    assert_eq!(
        validate_page_args(&value),
        Err(PageArgError::EmptySnapshotId)
    );
}

#[test]
fn test_page_validate_page_args_offset_boundaries() {
    let min_ok = Args {
        offset: Some(0),
        pid: Some(42),
        ..Args::default()
    };
    let max_ok = Args {
        offset: Some(4000),
        snapshot_id: Some("id".to_owned()),
        pid: Some(42),
        ..Args::default()
    };
    let below = Args {
        offset: Some(-1),
        pid: Some(42),
        ..Args::default()
    };
    let above = Args {
        offset: Some(4001),
        snapshot_id: Some("id".to_owned()),
        pid: Some(42),
        ..Args::default()
    };

    assert_eq!(
        (
            validate_page_args(&min_ok),
            validate_page_args(&max_ok),
            validate_page_args(&below),
            validate_page_args(&above),
        ),
        (
            Ok(()),
            Ok(()),
            Err(PageArgError::OffsetOutOfRange),
            Err(PageArgError::OffsetOutOfRange)
        )
    );
}

#[test]
fn test_page_validate_page_args_limit_boundaries() {
    let min_ok = Args {
        limit: 1,
        pid: Some(42),
        ..Args::default()
    };
    let max_ok = Args {
        limit: 1000,
        pid: Some(42),
        ..Args::default()
    };
    let zero = Args {
        limit: 0,
        pid: Some(42),
        ..Args::default()
    };
    let above = Args {
        limit: 1001,
        pid: Some(42),
        ..Args::default()
    };

    assert_eq!(
        (
            validate_page_args(&min_ok),
            validate_page_args(&max_ok),
            validate_page_args(&zero),
            validate_page_args(&above),
        ),
        (
            Ok(()),
            Ok(()),
            Err(PageArgError::LimitOutOfRange),
            Err(PageArgError::LimitOutOfRange)
        )
    );
}

#[test]
fn test_page_validate_page_args_nonzero_offset_requires_snapshot_id() {
    let missing = Args {
        offset: Some(1),
        pid: Some(42),
        ..Args::default()
    };
    let present = Args {
        offset: Some(1),
        snapshot_id: Some("id".to_owned()),
        pid: Some(42),
        ..Args::default()
    };

    assert_eq!(
        validate_page_args(&missing),
        Err(PageArgError::OffsetRequiresSnapshotId)
    );
    assert_eq!(validate_page_args(&present), Ok(()));
}

#[test]
fn test_page_validate_page_args_pagination_requires_mode_ax() {
    let full = Args {
        limit: 50,
        mode: Mode::Full,
        pid: Some(42),
        ..Args::default()
    };
    let image = Args {
        limit: 50,
        mode: Mode::Image,
        pid: Some(42),
        ..Args::default()
    };
    let ax = Args {
        limit: 50,
        mode: Mode::Ax,
        pid: Some(42),
        ..Args::default()
    };

    assert_eq!(
        (
            validate_page_args(&full),
            validate_page_args(&image),
            validate_page_args(&ax),
        ),
        (
            Err(PageArgError::ModeNotAx),
            Err(PageArgError::ModeNotAx),
            Ok(())
        )
    );
}

#[test]
fn test_page_validate_page_args_pagination_requires_explicit_target() {
    let missing = Args {
        offset: Some(0),
        ..Args::default()
    };
    let blank_app = Args {
        offset: Some(0),
        app: Some("   ".to_owned()),
        ..Args::default()
    };
    let app = Args {
        offset: Some(0),
        app: Some("Safari".to_owned()),
        ..Args::default()
    };
    let pid = Args {
        offset: Some(0),
        pid: Some(42),
        ..Args::default()
    };

    assert_eq!(
        (
            validate_page_args(&missing),
            validate_page_args(&blank_app),
            validate_page_args(&app),
            validate_page_args(&pid),
        ),
        (
            Err(PageArgError::MissingTarget),
            Err(PageArgError::MissingTarget),
            Ok(()),
            Ok(()),
        )
    );
}

#[test]
fn test_page_validate_page_args_snapshot_id_and_limit_trigger_pagination() {
    let snapshot_mode = Args {
        snapshot_id: Some("id".to_owned()),
        mode: Mode::Full,
        pid: Some(42),
        ..Args::default()
    };
    let snapshot_target = Args {
        snapshot_id: Some("id".to_owned()),
        ..Args::default()
    };
    let snapshot_ok = Args {
        snapshot_id: Some("id".to_owned()),
        app: Some("Safari".to_owned()),
        ..Args::default()
    };

    assert_eq!(
        (
            validate_page_args(&snapshot_mode),
            validate_page_args(&snapshot_target),
            validate_page_args(&snapshot_ok),
        ),
        (
            Err(PageArgError::ModeNotAx),
            Err(PageArgError::MissingTarget),
            Ok(()),
        )
    );
}
