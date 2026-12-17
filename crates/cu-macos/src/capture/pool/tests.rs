// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for leased capture session pool semantics.

use super::CaptureLeasePool;

#[test]
fn test_pool_release_retain_false_and_missing_keys() {
    let mut pool = CaptureLeasePool::new(30.0, 4);
    assert!(pool.acquire("k1", 100.0));
    assert_eq!(pool.deadline("k1"), Some(130.0));
    pool.release("k1", true, 104.0);
    assert_eq!(pool.deadline("k1"), Some(134.0));
    pool.release("missing", true, 105.0);
    assert_eq!(pool.deadline("missing"), None);
    assert_eq!(pool.deadline("k1"), Some(134.0));
    pool.release("k1", false, 106.0);
    assert_eq!(pool.deadline("k1"), None);
    pool.release("k1", false, 107.0);
    assert!(pool.entries().is_empty());
}

#[test]
fn test_pool_evicts_empty_pool_and_breaks_deadline_ties_fairly() {
    let mut zero = CaptureLeasePool::new(30.0, 0);
    assert!(zero.acquire("k", 1.0));
    assert_eq!(zero.entries().len(), 1);

    let mut pool = CaptureLeasePool::new(30.0, 2);
    assert!(pool.acquire("a", 10.0));
    assert!(pool.acquire("b", 10.0));
    assert!(pool.acquire("c", 10.0));
    assert_eq!(
        pool.entries()
            .iter()
            .map(|entry| entry.key.as_str())
            .collect::<Vec<_>>(),
        vec!["b", "c"]
    );
    assert!(!pool.acquire("b", 11.0));
    assert_eq!(pool.deadline("b"), Some(41.0));
}

#[test]
fn test_pool_sweep_close_prefix_and_should_use_pool() {
    let mut pool = CaptureLeasePool::new(30.0, 4);
    assert!(pool.acquire("keep:1", 100.0));
    assert!(pool.acquire("drop:2", 100.0));
    pool.close_prefix("drop:");
    assert_eq!(
        pool.entries()
            .iter()
            .map(|entry| entry.key.as_str())
            .collect::<Vec<_>>(),
        vec!["keep:1"]
    );
    pool.sweep(130.0);
    assert!(pool.entries().is_empty());
    assert!(super::should_use_pool(true, Some(7)));
    assert!(!super::should_use_pool(false, Some(7)));
    assert!(!super::should_use_pool(true, None));
}
