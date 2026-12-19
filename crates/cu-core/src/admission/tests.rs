// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the admission gate bounds, the maintenance drain and the
//! bounded lock-slice wait.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::clock::MockClock;

use super::{
    Admission, AdmissionError, JOB_QUEUE_CAPACITY, LOCK_SLICE, LockWait, LockWaitSpec,
    MAX_PENDING_PER_CONNECTION, wait_for_lock,
};

fn fill_jobs(admission: &mut Admission, count: usize) -> Result<(), AdmissionError> {
    for _ in 0..count {
        admission.enqueue_job(|| {})?;
    }
    Ok(())
}

fn fill_pending(
    admission: &mut Admission,
    connection_id: &str,
    count: usize,
) -> Result<(), AdmissionError> {
    for _ in 0..count {
        admission.reserve_pending(connection_id)?;
    }
    Ok(())
}

fn advancing_clock(calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    let tick = Cell::new(0_u64);
    clock.expect_now().with().times(calls).returning(move || {
        let index = tick.get();
        tick.set(index.saturating_add(1));
        Duration::from_millis(index.saturating_mul(25))
    });
    clock
}

#[test]
fn test_admission_new_starts_idle() {
    // Act
    let admission = Admission::new();

    // Assert
    assert_eq!(admission.depth(), 0);
    assert_eq!(admission.queued_jobs(), 0);
    assert_eq!(admission.queued_maintenance(), 0);
    assert_eq!(admission.pending_for("conn-1"), 0);
}

#[test]
fn test_admission_debug_reports_the_counts() {
    // Arrange
    let admission = Admission::new();

    // Act
    let text = format!("{admission:?}");

    // Assert
    assert!(text.contains("Admission"));
    assert!(text.contains("depth"));
}

#[test]
fn test_admission_queues_256_jobs_and_refuses_the_257th() -> Result<(), AdmissionError> {
    // Arrange
    let mut admission = Admission::new();
    fill_jobs(&mut admission, JOB_QUEUE_CAPACITY)?;

    // Act
    let result = admission.enqueue_job(|| {});

    // Assert
    assert_eq!(JOB_QUEUE_CAPACITY, 256);
    assert_eq!(admission.queued_jobs(), 256);
    assert_eq!(result, Err(AdmissionError::QueueFull { capacity: 256 }));
    Ok(())
}

#[test]
fn test_admission_refuses_the_33rd_pending_request() -> Result<(), AdmissionError> {
    // Arrange
    let mut admission = Admission::new();
    fill_pending(&mut admission, "conn-1", MAX_PENDING_PER_CONNECTION)?;

    // Act
    let result = admission.reserve_pending("conn-1");

    // Assert
    assert_eq!(MAX_PENDING_PER_CONNECTION, 32);
    assert_eq!(admission.pending_for("conn-1"), 32);
    assert_eq!(result, Err(AdmissionError::PendingLimit { limit: 32 }));
    Ok(())
}

#[test]
fn test_admission_pending_limit_is_per_connection() -> Result<(), AdmissionError> {
    // Arrange
    let mut admission = Admission::new();
    fill_pending(&mut admission, "conn-1", MAX_PENDING_PER_CONNECTION)?;

    // Act
    let result = admission.reserve_pending("conn-2");

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(admission.pending_for("conn-2"), 1);
    Ok(())
}

#[test]
fn test_admission_release_pending_frees_a_slot() -> Result<(), AdmissionError> {
    // Arrange
    let mut admission = Admission::new();
    fill_pending(&mut admission, "conn-1", MAX_PENDING_PER_CONNECTION)?;

    // Act
    admission.release_pending("conn-1");
    let result = admission.reserve_pending("conn-1");

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(admission.pending_for("conn-1"), 32);
    Ok(())
}

#[test]
fn test_admission_release_pending_to_zero_clears_the_entry() -> Result<(), AdmissionError> {
    // Arrange
    let mut admission = Admission::new();
    admission.reserve_pending("conn-1")?;

    // Act
    admission.release_pending("conn-1");

    // Assert
    assert_eq!(admission.pending_for("conn-1"), 0);
    Ok(())
}

#[test]
fn test_admission_release_pending_unknown_connection_is_a_no_op() {
    // Arrange
    let mut admission = Admission::new();

    // Act
    admission.release_pending("missing");

    // Assert
    assert_eq!(admission.pending_for("missing"), 0);
}

#[test]
fn test_admission_enter_drains_maintenance_at_depth_zero() {
    // Arrange
    let mut admission = Admission::new();
    let ran = Arc::new(AtomicUsize::new(0));
    let marker = Arc::clone(&ran);
    admission.enqueue_maintenance(move || {
        marker.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    admission.enter();

    // Assert
    assert_eq!(admission.depth(), 1);
    assert_eq!(admission.queued_maintenance(), 0);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[test]
fn test_admission_enter_with_empty_maintenance_keeps_depth_one() {
    // Arrange
    let mut admission = Admission::new();

    // Act
    admission.enter();

    // Assert
    assert_eq!(admission.depth(), 1);
    assert_eq!(admission.queued_maintenance(), 0);
}

#[test]
fn test_admission_maintenance_drains_only_at_depth_zero() {
    // Arrange
    let mut admission = Admission::new();
    admission.enter();
    let ran = Arc::new(AtomicUsize::new(0));
    let marker = Arc::clone(&ran);
    admission.enqueue_maintenance(move || {
        marker.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    admission.enter();
    let ran_at_two = ran.load(Ordering::SeqCst);
    admission.exit();
    let ran_at_one = ran.load(Ordering::SeqCst);
    admission.exit();

    // Assert
    assert_eq!(ran_at_two, 0);
    assert_eq!(ran_at_one, 0);
    assert_eq!(admission.depth(), 0);
    assert_eq!(admission.queued_maintenance(), 0);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}

#[test]
fn test_admission_lock_wait_acquires_after_three_25ms_slices() {
    // Arrange
    let clock = advancing_clock(4);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(100));
    let attempts = Cell::new(0_u32);
    let attempt = || {
        let count = attempts.get();
        attempts.set(count.saturating_add(1));
        (count >= 3).then_some(())
    };

    // Act
    let result = wait_for_lock(&spec, attempt, || false);

    // Assert
    assert_eq!(
        result,
        Ok((
            (),
            LockWait {
                slices: vec![LOCK_SLICE, LOCK_SLICE, LOCK_SLICE],
                waited: Duration::from_millis(75),
            }
        ))
    );
    assert_eq!(attempts.get(), 4);
    assert_eq!(LOCK_SLICE, Duration::from_millis(25));
}

#[test]
fn test_admission_lock_wait_last_slice_is_bounded_by_the_budget() {
    // Arrange
    let clock = advancing_clock(3);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(60));
    let attempts = Cell::new(0_u32);
    let attempt = || {
        let count = attempts.get();
        attempts.set(count.saturating_add(1));
        (count >= 2).then_some(())
    };

    // Act
    let result = wait_for_lock(&spec, attempt, || false);

    // Assert
    assert_eq!(
        result,
        Ok((
            (),
            LockWait {
                slices: vec![LOCK_SLICE, Duration::from_millis(10)],
                waited: Duration::from_millis(50),
            }
        ))
    );
}

#[test]
fn test_admission_lock_wait_immediate_acquire_has_no_slices() {
    // Arrange
    let clock = advancing_clock(1);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(100));

    // Act
    let result = wait_for_lock(&spec, || Some(()), || false);

    // Assert
    assert_eq!(
        result,
        Ok((
            (),
            LockWait {
                slices: Vec::new(),
                waited: Duration::from_millis(0),
            }
        ))
    );
}

#[test]
fn test_admission_lock_wait_cancelled_returns_lock_cancelled() {
    // Arrange
    let clock = advancing_clock(1);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(100));
    let attempts = Cell::new(0_u32);

    // Act
    let result = wait_for_lock(
        &spec,
        || {
            attempts.set(attempts.get().saturating_add(1));
            Some(())
        },
        || true,
    );

    // Assert
    assert_eq!(result, Err(AdmissionError::LockCancelled));
    assert_eq!(attempts.get(), 0);
}

#[test]
fn test_admission_lock_wait_timeout_returns_lock_timeout() {
    // Arrange
    let clock = advancing_clock(4);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(75));

    // Act
    let result = wait_for_lock(&spec, || None::<()>, || false);

    // Assert
    assert_eq!(
        result,
        Err(AdmissionError::LockTimeout {
            waited: Duration::from_millis(75),
        })
    );
}

#[test]
fn test_admission_lock_wait_frozen_clock_stops_after_max_slices() {
    // Arrange
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .with()
        .times(5)
        .return_const(Duration::ZERO);
    let spec = LockWaitSpec::new(&clock, Duration::from_millis(100));

    // Act
    let result = wait_for_lock(&spec, || None::<()>, || false);

    // Assert
    assert_eq!(
        result,
        Err(AdmissionError::LockTimeout {
            waited: Duration::ZERO,
        })
    );
}

#[test]
fn test_admission_error_display_returns_each_message() {
    // Act
    let queue = AdmissionError::QueueFull { capacity: 256 }.to_string();
    let pending = AdmissionError::PendingLimit { limit: 32 }.to_string();
    let timeout = AdmissionError::LockTimeout {
        waited: Duration::from_millis(60),
    }
    .to_string();
    let cancelled = AdmissionError::LockCancelled.to_string();

    // Assert
    assert_eq!(queue, "the job queue is full (256 jobs)");
    assert_eq!(pending, "the pending request limit of 32 is reached");
    assert_eq!(timeout, "the admission lock was not acquired in time");
    assert_eq!(cancelled, "the admission lock wait was cancelled");
}
