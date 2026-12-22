// SPDX-License-Identifier: LicenseRef-Proprietary

//! Runtime-loaded SkyLight symbol bundle (RE4 RT35).
//!
//! `SkyLight.framework` is loaded at runtime with `dlopen` and each symbol is
//! resolved lazily through `dlsym`, cached including a NULL result. Missing
//! symbols return a typed error and never fall back to a global post.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard};

use cu_core::record::secure_input::SecureInputProbe;

/// The runtime path of the SkyLight private framework.
pub const SKYLIGHT_PATH: &str = "/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";

/// The recovered address of `SkyLight.canReleaseTemporaryKeyFocus.getter`.
pub const CAN_RELEASE_TEMPORARY_KEY_FOCUS_ADDRESS: u64 = 0x1_0043_8948;

/// The recovered address of `SkyLight.isAvailable`.
pub const IS_AVAILABLE_ADDRESS: u64 = 0x1_0043_8964;

/// The total symbol count of the recovered SkyLight contract.
pub const SYMBOL_CONTRACT_SIZE: usize = 27;

/// The recovered contract symbols still unnamed in the evidence (OPEN-7).
pub const UNRESOLVED_SYMBOL_COUNT: usize = 11;

/// The seven recovered Swift wrapper names (implemented by the bundle API).
pub const RECOVERED_WRAPPER_NAMES: [&str; 7] = [
    "focusWindow",
    "focusWindowWithoutRaise",
    "activateProcessNoRaise",
    "defocusWindow",
    "bringToFrontRaising",
    "restoreFrontNoWindows",
    "postEventToPid",
];

/// One recovered SkyLight C symbol resolved through `dlsym`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Symbol {
    /// `SLPSPostEventRecordTo`.
    SlpsPostEventRecordTo,
    /// `SLPSPostEventToProcess`.
    SlpsPostEventToProcess,
    /// `SLPSSetFrontProcessWithOptions`.
    SlpsSetFrontProcessWithOptions,
    /// `SLPSReleaseKeyFocusWithID`.
    SlpsReleaseKeyFocusWithId,
    /// `_SLPSGetFrontProcess`.
    SlpsGetFrontProcess,
    /// `SLSEventAuthenticationMessage`.
    SlsEventAuthenticationMessage,
    /// `CGEventSetWindowLocation`.
    CgEventSetWindowLocation,
    /// `kCGSSessionSecureInputPID`.
    SessionSecureInputPid,
    /// `kCGSSessionScreenIsLocked`.
    SessionScreenIsLocked,
}

impl Symbol {
    /// Every recovered SkyLight C symbol.
    pub const ALL: [Self; 9] = [
        Self::SlpsPostEventRecordTo,
        Self::SlpsPostEventToProcess,
        Self::SlpsSetFrontProcessWithOptions,
        Self::SlpsReleaseKeyFocusWithId,
        Self::SlpsGetFrontProcess,
        Self::SlsEventAuthenticationMessage,
        Self::CgEventSetWindowLocation,
        Self::SessionSecureInputPid,
        Self::SessionScreenIsLocked,
    ];

    /// Return the exact C symbol name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SlpsPostEventRecordTo => "SLPSPostEventRecordTo",
            Self::SlpsPostEventToProcess => "SLPSPostEventToProcess",
            Self::SlpsSetFrontProcessWithOptions => "SLPSSetFrontProcessWithOptions",
            Self::SlpsReleaseKeyFocusWithId => "SLPSReleaseKeyFocusWithID",
            Self::SlpsGetFrontProcess => "_SLPSGetFrontProcess",
            Self::SlsEventAuthenticationMessage => "SLSEventAuthenticationMessage",
            Self::CgEventSetWindowLocation => "CGEventSetWindowLocation",
            Self::SessionSecureInputPid => "kCGSSessionSecureInputPID",
            Self::SessionScreenIsLocked => "kCGSSessionScreenIsLocked",
        }
    }
}

/// One typed failure of the SkyLight symbol bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkylightError {
    /// The named symbol did not resolve (`dlsym` returned NULL).
    MissingSymbol(Symbol),
}

impl fmt::Display for SkylightError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingSymbol(symbol) => {
                write!(formatter, "missing_symbol: {}", symbol.name())
            }
        }
    }
}

impl std::error::Error for SkylightError {}

type Resolver = Box<dyn Fn(Symbol) -> Option<usize> + Send + Sync>;

/// The lazily resolved, cached SkyLight symbol bundle.
pub struct Skylight {
    resolver: Resolver,
    cache: Mutex<HashMap<Symbol, Option<usize>>>,
}

impl fmt::Debug for Skylight {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Skylight").finish_non_exhaustive()
    }
}

/// Lock the symbol cache, recovering from a poisoned lock.
fn lock_cache(
    cache: &Mutex<HashMap<Symbol, Option<usize>>>,
) -> MutexGuard<'_, HashMap<Symbol, Option<usize>>> {
    cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Skylight {
    /// Create the bundle over the runtime-loaded SkyLight framework.
    #[must_use]
    pub fn new() -> Self {
        let library = crate::ffi::DynamicLibrary::open(SKYLIGHT_PATH);
        Self::with_resolver(move |symbol| {
            library
                .as_ref()
                .and_then(|library| library.symbol(symbol.name()))
        })
    }

    /// Create a bundle over an injected symbol resolver.
    #[must_use]
    pub(crate) fn with_resolver<F>(resolver: F) -> Self
    where
        F: Fn(Symbol) -> Option<usize> + Send + Sync + 'static,
    {
        Self {
            resolver: Box::new(resolver),
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn cached(&self, symbol: Symbol) -> Option<usize> {
        let mut cache = lock_cache(&self.cache);
        if let Some(value) = cache.get(&symbol) {
            return *value;
        }
        let resolved = (self.resolver)(symbol);
        cache.insert(symbol, resolved);
        resolved
    }

    /// Resolve one symbol lazily and cache the result.
    ///
    /// # Errors
    ///
    /// Return [`SkylightError::MissingSymbol`] when `dlsym` returned NULL.
    pub fn resolve(&self, symbol: Symbol) -> Result<usize, SkylightError> {
        self.cached(symbol)
            .ok_or(SkylightError::MissingSymbol(symbol))
    }

    /// Return whether `SLPSReleaseKeyFocusWithID` resolved.
    ///
    /// Reads the cached pointer of the recovered
    /// `SkyLight.canReleaseTemporaryKeyFocus.getter` (0x100438948).
    #[must_use]
    pub fn can_release_temporary_key_focus(&self) -> bool {
        self.is_available()
    }

    /// Return whether `SLPSReleaseKeyFocusWithID` resolved.
    ///
    /// Mirrors the recovered `SkyLight.isAvailable` (0x100438964): availability
    /// is the cached function pointer being non-NULL.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.resolve(Symbol::SlpsReleaseKeyFocusWithId).is_ok()
    }

    /// Return whether the SkyLight window-location API is available.
    ///
    /// The dedicated `windowLocationAvailable` wrapper is not recovered
    /// (Gap 43, OPEN-7), so this gate reads the recovered bundle availability
    /// predicate. A missing symbol returns `false`, and no caller posts
    /// globally.
    #[must_use]
    pub fn window_location_available(&self) -> bool {
        self.is_available()
    }
}

impl Default for Skylight {
    fn default() -> Self {
        Self::new()
    }
}

/// The literal dictionary key used when the SkyLight symbol lookup fails.
pub(crate) const FALLBACK_SECURE_INPUT_PID_KEY: &str = "kCGSSessionSecureInputPID";

/// Return the session dictionary key for the resolved SkyLight symbol state.
pub(crate) fn secure_input_key(resolved_symbol: Option<usize>) -> &'static str {
    match resolved_symbol {
        Some(_) => cu_core::record::secure_input::SECURE_INPUT_PID_KEY,
        None => FALLBACK_SECURE_INPUT_PID_KEY,
    }
}

/// Read the secure-input owner from the GUI session dictionary unconditionally.
///
/// The dictionary key is the literal fallback when the SkyLight symbol lookup
/// fails, so a missing symbol never blocks the read.
pub(crate) fn secure_input_owner_with(
    resolved_symbol: Option<usize>,
    read_session: impl FnOnce(&str) -> Option<i32>,
) -> Option<i32> {
    read_session(secure_input_key(resolved_symbol))
}

/// The macOS secure-input probe over `kCGSSessionSecureInputPID`.
pub struct SystemSecureInputProbe {
    owner: Box<dyn Fn() -> Option<i32> + Send + Sync>,
}

impl fmt::Debug for SystemSecureInputProbe {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemSecureInputProbe")
            .finish_non_exhaustive()
    }
}

impl SystemSecureInputProbe {
    /// Build the probe over the runtime-loaded SkyLight bundle and GUI session.
    #[must_use]
    pub fn new() -> Self {
        let skylight = Skylight::new();
        let resolved = skylight.resolve(Symbol::SessionSecureInputPid).ok();
        Self::with_reader(move || {
            secure_input_owner_with(resolved, |_key| crate::ffi::session_secure_input_pid())
        })
    }

    /// Build the probe over an injected session reader.
    #[must_use]
    pub(crate) fn with_reader<F>(reader: F) -> Self
    where
        F: Fn() -> Option<i32> + Send + Sync + 'static,
    {
        Self {
            owner: Box::new(reader),
        }
    }
}

impl Default for SystemSecureInputProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl SecureInputProbe for SystemSecureInputProbe {
    fn owner_pid(&self) -> Option<i32> {
        (self.owner)()
    }

    fn is_secure_input_owner(&self, pid: i32) -> bool {
        self.owner_pid() == Some(pid)
    }
}

#[cfg(test)]
mod tests;
