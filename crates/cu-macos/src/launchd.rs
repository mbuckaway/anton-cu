// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-user launch agent registration over ServiceManagement (`SMAppService`).
//!
//! The bundled plist `io.github.mbuckaway.anton-cu.service.plist` carries no
//! `MachServices` key (RD-2, D-04) and the service binds its own socket (RD-2A).
//! The platform calls live in the single `ffi` module (RS-7). This module maps
//! the ServiceManagement status and error codes to typed outcomes.

use std::fmt;

use crate::ffi::SmAgentOutcome;

/// The launch agent label and plist file stem.
pub const LAUNCH_AGENT_LABEL: &str = "io.github.mbuckaway.anton-cu.service";

/// The first program argument of the bundled service binary.
pub const LAUNCH_AGENT_ARGV0: &str = "anton-cu";

/// The second program argument of the bundled service binary.
pub const LAUNCH_AGENT_ARGV1: &str = "service";

/// The bundle identifier associated with the launch agent.
pub const LAUNCH_AGENT_ASSOCIATED_BUNDLE: &str = "io.github.mbuckaway.anton-cu";

/// The bundled `Contents/Library/LaunchAgents` plist file name.
const LAUNCH_AGENT_PLIST_NAME: &str = "io.github.mbuckaway.anton-cu.service.plist";

/// The raw `SMAppServiceStatusNotRegistered` value (SMAppService.h).
const SM_STATUS_NOT_REGISTERED: isize = 0;

/// The raw `SMAppServiceStatusEnabled` value.
const SM_STATUS_ENABLED: isize = 1;

/// The raw `SMAppServiceStatusRequiresApproval` value.
const SM_STATUS_REQUIRES_APPROVAL: isize = 2;

/// The raw `SMAppServiceStatusNotFound` value.
const SM_STATUS_NOT_FOUND: isize = 3;

/// The ServiceManagement error code `kSMErrorInternalFailure` (SMErrors.h).
const SM_ERROR_INTERNAL_FAILURE: isize = 2;

/// The ServiceManagement error code `kSMErrorInvalidSignature`.
const SM_ERROR_INVALID_SIGNATURE: isize = 3;

/// The ServiceManagement error code `kSMErrorAuthorizationFailure`.
const SM_ERROR_AUTHORIZATION_FAILURE: isize = 4;

/// The ServiceManagement error code `kSMErrorToolNotValid`.
const SM_ERROR_TOOL_NOT_VALID: isize = 5;

/// The ServiceManagement error code `kSMErrorJobNotFound`.
const SM_ERROR_JOB_NOT_FOUND: isize = 6;

/// The ServiceManagement error code `kSMErrorServiceUnavailable`.
const SM_ERROR_SERVICE_UNAVAILABLE: isize = 7;

/// The ServiceManagement error code `kSMErrorJobPlistNotFound`.
const SM_ERROR_JOB_PLIST_NOT_FOUND: isize = 8;

/// The ServiceManagement error code `kSMErrorJobMustBeEnabled`.
const SM_ERROR_JOB_MUST_BE_ENABLED: isize = 9;

/// The ServiceManagement error code `kSMErrorInvalidPlist`.
const SM_ERROR_INVALID_PLIST: isize = 10;

/// The ServiceManagement error code `kSMErrorLaunchDeniedByUser`.
const SM_ERROR_LAUNCH_DENIED_BY_USER: isize = 11;

/// The ServiceManagement error code `kSMErrorAlreadyRegistered`.
const SM_ERROR_ALREADY_REGISTERED: isize = 12;

/// The registration state of the per-user launch agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchAgentState {
    /// The agent is registered and eligible to run.
    Registered,
    /// The agent is not registered.
    NotRegistered,
}

/// Why a launch agent operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchAgentError {
    /// ServiceManagement refused the request: bad signature, bad plist, missing bundle or user denial.
    NotAllowed,
    /// launchd or ServiceManagement failed without a refusal reason.
    LaunchdFailure,
}

impl fmt::Display for LaunchAgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAllowed => formatter.write_str("launch agent is not allowed"),
            Self::LaunchdFailure => formatter.write_str("launchd request failed"),
        }
    }
}

impl std::error::Error for LaunchAgentError {}

/// The platform boundary for launch agent registration.
///
/// Unit tests replace the boundary with a `mockall` double.
#[cfg_attr(test, mockall::automock)]
pub trait LaunchAgentBackend {
    /// Register the launch agent.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::NotAllowed`] when ServiceManagement refuses
    /// the request, and [`LaunchAgentError::LaunchdFailure`] on any other
    /// failure.
    fn register(&self) -> Result<(), LaunchAgentError>;

    /// Unregister the launch agent.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::NotAllowed`] when ServiceManagement refuses
    /// the request, and [`LaunchAgentError::LaunchdFailure`] on any other
    /// failure.
    fn unregister(&self) -> Result<(), LaunchAgentError>;

    /// Return the registration state.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::LaunchdFailure`] when the status is not
    /// available.
    fn status(&self) -> Result<LaunchAgentState, LaunchAgentError>;
}

/// The per-user launch agent registration handle.
pub struct LaunchAgent {
    backend: Box<dyn LaunchAgentBackend>,
}

impl fmt::Debug for LaunchAgent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LaunchAgent")
            .finish_non_exhaustive()
    }
}

impl LaunchAgent {
    /// Return the launch agent backed by ServiceManagement.
    #[must_use]
    pub fn system() -> Self {
        Self::with_backend(Box::new(SystemBackend::system()))
    }

    /// Return the launch agent over an injected backend.
    #[must_use]
    pub fn with_backend(backend: Box<dyn LaunchAgentBackend>) -> Self {
        Self { backend }
    }

    /// Register the launch agent.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::NotAllowed`] when ServiceManagement refuses
    /// the request, and [`LaunchAgentError::LaunchdFailure`] on any other
    /// failure.
    pub fn register(&self) -> Result<(), LaunchAgentError> {
        self.backend.register()
    }

    /// Unregister the launch agent.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::NotAllowed`] when ServiceManagement refuses
    /// the request, and [`LaunchAgentError::LaunchdFailure`] on any other
    /// failure.
    pub fn unregister(&self) -> Result<(), LaunchAgentError> {
        self.backend.unregister()
    }

    /// Return the registration state.
    ///
    /// # Errors
    ///
    /// Return [`LaunchAgentError::LaunchdFailure`] when the status is not
    /// available.
    pub fn status(&self) -> Result<LaunchAgentState, LaunchAgentError> {
        self.backend.status()
    }
}

/// Map one raw `SMAppServiceStatus` value to a launch agent state.
///
/// `SMAppServiceStatusEnabled` and `SMAppServiceStatusRequiresApproval` mean
/// the agent is registered. `SMAppServiceStatusNotFound` and unknown values
/// are launchd failures.
///
/// # Errors
///
/// Return [`LaunchAgentError::LaunchdFailure`] for `SMAppServiceStatusNotFound`
/// and for any value outside the documented enum.
pub(crate) fn map_status(raw: isize) -> Result<LaunchAgentState, LaunchAgentError> {
    match raw {
        SM_STATUS_NOT_REGISTERED => Ok(LaunchAgentState::NotRegistered),
        SM_STATUS_ENABLED | SM_STATUS_REQUIRES_APPROVAL => Ok(LaunchAgentState::Registered),
        SM_STATUS_NOT_FOUND => Err(LaunchAgentError::LaunchdFailure),
        _ => Err(LaunchAgentError::LaunchdFailure),
    }
}

/// Map one ServiceManagement error code to a typed launch agent error.
///
/// The refusal codes come from `SMErrors.h`: `kSMErrorInvalidSignature`,
/// `kSMErrorAuthorizationFailure`, `kSMErrorToolNotValid`,
/// `kSMErrorJobPlistNotFound`, `kSMErrorInvalidPlist` and
/// `kSMErrorLaunchDeniedByUser`. Other codes are launchd failures.
#[must_use]
pub(crate) fn map_error_code(code: isize) -> LaunchAgentError {
    match code {
        SM_ERROR_INVALID_SIGNATURE
        | SM_ERROR_AUTHORIZATION_FAILURE
        | SM_ERROR_TOOL_NOT_VALID
        | SM_ERROR_JOB_PLIST_NOT_FOUND
        | SM_ERROR_INVALID_PLIST
        | SM_ERROR_LAUNCH_DENIED_BY_USER => LaunchAgentError::NotAllowed,
        SM_ERROR_INTERNAL_FAILURE
        | SM_ERROR_JOB_NOT_FOUND
        | SM_ERROR_SERVICE_UNAVAILABLE
        | SM_ERROR_JOB_MUST_BE_ENABLED
        | SM_ERROR_ALREADY_REGISTERED => LaunchAgentError::LaunchdFailure,
        _ => LaunchAgentError::LaunchdFailure,
    }
}

/// Map one ServiceManagement call outcome to a result.
///
/// # Errors
///
/// Return [`LaunchAgentError::NotAllowed`] for a refusal code and
/// [`LaunchAgentError::LaunchdFailure`] for any other failure or an
/// unavailable ServiceManagement class.
pub(crate) fn map_outcome(outcome: SmAgentOutcome) -> Result<(), LaunchAgentError> {
    match outcome {
        SmAgentOutcome::Success => Ok(()),
        SmAgentOutcome::ErrorCode(code) => Err(map_error_code(code)),
        SmAgentOutcome::Unavailable => Err(LaunchAgentError::LaunchdFailure),
    }
}

/// The ServiceManagement register or unregister callback.
type ServiceActionFn = fn(&str) -> SmAgentOutcome;

/// The ServiceManagement status callback.
type ServiceStatusFn = fn(&str) -> Option<isize>;

/// The `SMAppService` backend over the FFI wrappers.
struct SystemBackend {
    register: ServiceActionFn,
    unregister: ServiceActionFn,
    status: ServiceStatusFn,
}

impl SystemBackend {
    fn new(
        register: ServiceActionFn,
        unregister: ServiceActionFn,
        status: ServiceStatusFn,
    ) -> Self {
        Self {
            register,
            unregister,
            status,
        }
    }

    fn system() -> Self {
        Self::new(
            crate::ffi::sm_launch_agent_register,
            crate::ffi::sm_launch_agent_unregister,
            crate::ffi::sm_launch_agent_status,
        )
    }
}

impl LaunchAgentBackend for SystemBackend {
    fn register(&self) -> Result<(), LaunchAgentError> {
        map_outcome((self.register)(LAUNCH_AGENT_PLIST_NAME))
    }

    fn unregister(&self) -> Result<(), LaunchAgentError> {
        map_outcome((self.unregister)(LAUNCH_AGENT_PLIST_NAME))
    }

    fn status(&self) -> Result<LaunchAgentState, LaunchAgentError> {
        let raw = (self.status)(LAUNCH_AGENT_PLIST_NAME).ok_or(LaunchAgentError::LaunchdFailure)?;
        map_status(raw)
    }
}

#[cfg(test)]
mod tests;
