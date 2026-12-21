// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the runtime-loaded SkyLight symbol bundle.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cu_core::record::secure_input::SecureInputProbe;

use super::{
    CAN_RELEASE_TEMPORARY_KEY_FOCUS_ADDRESS, FALLBACK_SECURE_INPUT_PID_KEY, IS_AVAILABLE_ADDRESS,
    RECOVERED_WRAPPER_NAMES, SKYLIGHT_PATH, SYMBOL_CONTRACT_SIZE, Skylight, SkylightError, Symbol,
    SystemSecureInputProbe, UNRESOLVED_SYMBOL_COUNT, secure_input_key, secure_input_owner_with,
};

#[test]
fn test_skylight_contract_counts_known_names_and_unresolved_slots() {
    // Act
    let counts = (
        Symbol::ALL.len(),
        RECOVERED_WRAPPER_NAMES.len(),
        UNRESOLVED_SYMBOL_COUNT,
    );

    // Assert
    assert_eq!(counts, (9, 7, 11));
    assert_eq!(counts.0 + counts.1 + counts.2, SYMBOL_CONTRACT_SIZE);
    assert_eq!(SYMBOL_CONTRACT_SIZE, 27);
}

#[test]
fn test_skylight_symbol_names_are_the_recovered_c_names() {
    // Act
    let names = Symbol::ALL.map(Symbol::name);

    // Assert
    assert_eq!(
        names,
        [
            "SLPSPostEventRecordTo",
            "SLPSPostEventToProcess",
            "SLPSSetFrontProcessWithOptions",
            "SLPSReleaseKeyFocusWithID",
            "_SLPSGetFrontProcess",
            "SLSEventAuthenticationMessage",
            "CGEventSetWindowLocation",
            "kCGSSessionSecureInputPID",
            "kCGSSessionScreenIsLocked",
        ]
    );
}

#[test]
fn test_skylight_wrapper_names_are_the_recovered_contract_names() {
    // Act
    let names = RECOVERED_WRAPPER_NAMES;

    // Assert
    assert_eq!(
        names,
        [
            "focusWindow",
            "focusWindowWithoutRaise",
            "activateProcessNoRaise",
            "defocusWindow",
            "bringToFrontRaising",
            "restoreFrontNoWindows",
            "postEventToPid",
        ]
    );
}

#[test]
fn test_skylight_path_and_gate_addresses_match_the_recovered_values() {
    // Act
    let values = (
        SKYLIGHT_PATH,
        CAN_RELEASE_TEMPORARY_KEY_FOCUS_ADDRESS,
        IS_AVAILABLE_ADDRESS,
    );

    // Assert
    assert_eq!(
        values,
        (
            "/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight",
            0x1_0043_8948,
            0x1_0043_8964,
        )
    );
}

#[test]
fn test_skylight_resolve_caches_a_found_symbol() {
    // Arrange
    let calls = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&calls);
    let bundle = Skylight::with_resolver(move |symbol| {
        counter.fetch_add(1, Ordering::SeqCst);
        (symbol == Symbol::SlpsReleaseKeyFocusWithId).then_some(0x1234)
    });

    // Act
    let first = bundle.resolve(Symbol::SlpsReleaseKeyFocusWithId);
    let second = bundle.resolve(Symbol::SlpsReleaseKeyFocusWithId);

    // Assert
    assert_eq!((first, second), (Ok(0x1234), Ok(0x1234)));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_skylight_resolve_caches_a_missing_symbol_as_typed_failure() {
    // Arrange
    let calls = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&calls);
    let bundle = Skylight::with_resolver(move |_symbol| {
        counter.fetch_add(1, Ordering::SeqCst);
        None
    });

    // Act
    let first = bundle.resolve(Symbol::SlpsGetFrontProcess);
    let second = bundle.resolve(Symbol::SlpsGetFrontProcess);

    // Assert
    assert_eq!(
        (first, second),
        (
            Err(SkylightError::MissingSymbol(Symbol::SlpsGetFrontProcess)),
            Err(SkylightError::MissingSymbol(Symbol::SlpsGetFrontProcess)),
        )
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_skylight_missing_symbol_display_returns_missing_symbol_with_name() {
    // Arrange
    let error = SkylightError::MissingSymbol(Symbol::SlpsPostEventRecordTo);

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(message, "missing_symbol: SLPSPostEventRecordTo");
}

#[test]
fn test_skylight_is_available_true_when_release_symbol_resolves() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| Some(0x2000));

    // Act
    let available = bundle.is_available();

    // Assert
    assert!(available);
}

#[test]
fn test_skylight_is_available_false_when_release_symbol_is_missing() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| None);

    // Act
    let available = bundle.is_available();

    // Assert
    assert!(!available);
}

#[test]
fn test_skylight_can_release_temporary_key_focus_matches_is_available() {
    // Arrange
    let bundle = Skylight::with_resolver(|symbol| {
        (symbol == Symbol::SlpsReleaseKeyFocusWithId).then_some(0x3000)
    });

    // Act
    let gate = (
        bundle.can_release_temporary_key_focus(),
        bundle.is_available(),
    );

    // Assert
    assert_eq!(gate, (true, true));
}

#[test]
fn test_skylight_can_release_temporary_key_focus_false_when_missing() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| None);

    // Act
    let gate = bundle.can_release_temporary_key_focus();

    // Assert
    assert!(!gate);
}

#[test]
fn test_skylight_resolves_each_known_symbol_through_the_single_resolver() {
    // Arrange
    let addresses: HashMap<Symbol, usize> = Symbol::ALL
        .into_iter()
        .enumerate()
        .map(|(index, symbol)| (symbol, index + 1))
        .collect();
    let bundle = Skylight::with_resolver(move |symbol| addresses.get(&symbol).copied());

    // Act
    let resolved = Symbol::ALL.map(|symbol| bundle.resolve(symbol));

    // Assert
    assert_eq!(
        resolved,
        [
            Ok(1),
            Ok(2),
            Ok(3),
            Ok(4),
            Ok(5),
            Ok(6),
            Ok(7),
            Ok(8),
            Ok(9),
        ]
    );
}

#[test]
fn test_skylight_default_constructs_the_runtime_bundle() {
    // Arrange
    let bundle = Skylight::default();

    // Act
    let result = bundle.resolve(Symbol::SlpsReleaseKeyFocusWithId);

    // Assert
    assert!(
        matches!(result, Ok(address) if address != 0)
            || matches!(result, Err(SkylightError::MissingSymbol(_)))
    );
}

#[test]
fn test_skylight_window_location_available_true_when_availability_symbol_resolves() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| Some(0x4000));

    // Act
    let available = bundle.window_location_available();

    // Assert
    assert!(available);
}

#[test]
fn test_skylight_window_location_available_false_when_symbol_is_missing() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| None);

    // Act
    let available = bundle.window_location_available();

    // Assert
    assert!(!available);
}

#[test]
fn test_skylight_debug_reports_the_type() {
    // Arrange
    let bundle = Skylight::with_resolver(|_symbol| None);

    // Act
    let debug = format!("{bundle:?}");

    // Assert
    assert!(debug.contains("Skylight"));
}

fn poison<T: Send>(mutex: &Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_skylight_resolve_recovers_after_poisoned_cache_lock() {
    // Arrange
    let calls = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&calls);
    let bundle = Skylight::with_resolver(move |symbol| {
        counter.fetch_add(1, Ordering::SeqCst);
        (symbol == Symbol::SlpsReleaseKeyFocusWithId).then_some(0x1234)
    });
    poison(&bundle.cache);

    // Act
    let first = bundle.resolve(Symbol::SlpsReleaseKeyFocusWithId);
    let second = bundle.resolve(Symbol::SlpsReleaseKeyFocusWithId);

    // Assert
    assert_eq!((first, second), (Ok(0x1234), Ok(0x1234)));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_skylight_secure_input_owner_with_resolved_symbol_reads_session() {
    // Arrange
    let key_seen = RefCell::new(String::new());

    // Act
    let owner = secure_input_owner_with(Some(0x1234), |key| {
        *key_seen.borrow_mut() = key.to_owned();
        Some(4242)
    });

    // Assert
    assert_eq!(owner, Some(4242));
    assert_eq!(
        key_seen.borrow().as_str(),
        cu_core::record::secure_input::SECURE_INPUT_PID_KEY
    );
}

#[test]
fn test_skylight_secure_input_owner_with_unresolved_symbol_reads_with_fallback_key() {
    // Arrange
    let key_seen = RefCell::new(String::new());

    // Act
    let owner = secure_input_owner_with(None, |key| {
        *key_seen.borrow_mut() = key.to_owned();
        Some(4242)
    });

    // Assert
    assert_eq!(owner, Some(4242));
    assert_eq!(key_seen.borrow().as_str(), FALLBACK_SECURE_INPUT_PID_KEY);
    assert_eq!(FALLBACK_SECURE_INPUT_PID_KEY, "kCGSSessionSecureInputPID");
}

#[test]
fn test_skylight_secure_input_key_uses_core_key_or_literal_fallback() {
    // Act
    let resolved = secure_input_key(Some(0x1234));
    let unresolved = secure_input_key(None);

    // Assert
    assert_eq!(
        (resolved, unresolved),
        (
            cu_core::record::secure_input::SECURE_INPUT_PID_KEY,
            FALLBACK_SECURE_INPUT_PID_KEY,
        )
    );
}

#[test]
fn test_skylight_system_secure_input_probe_returns_owner_pid() {
    // Arrange
    let probe = SystemSecureInputProbe::with_reader(|| Some(4242));

    // Act
    let owner = probe.owner_pid();

    // Assert
    assert_eq!(owner, Some(4242));
}

#[test]
fn test_skylight_system_secure_input_probe_without_owner_returns_none() {
    // Arrange
    let probe = SystemSecureInputProbe::with_reader(|| None);

    // Act
    let owner = probe.owner_pid();

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_skylight_system_secure_input_probe_matches_owner_pid() {
    // Arrange
    let probe = SystemSecureInputProbe::with_reader(|| Some(4242));

    // Act
    let owned = probe.is_secure_input_owner(4242);

    // Assert
    assert!(owned);
}

#[test]
fn test_skylight_system_secure_input_probe_rejects_other_pid() {
    // Arrange
    let probe = SystemSecureInputProbe::with_reader(|| Some(4242));

    // Act
    let owned = probe.is_secure_input_owner(7);

    // Assert
    assert!(!owned);
}

#[test]
fn test_skylight_system_secure_input_probe_debug_is_non_exhaustive() {
    // Arrange
    let probe = SystemSecureInputProbe::with_reader(|| None);

    // Act
    let debug = format!("{probe:?}");

    // Assert
    assert_eq!(debug, "SystemSecureInputProbe { .. }");
}

#[test]
fn test_skylight_system_secure_input_probe_default_constructs() {
    // Act
    let probe = SystemSecureInputProbe::default();

    // Assert
    assert_eq!(format!("{probe:?}"), "SystemSecureInputProbe { .. }");
}
