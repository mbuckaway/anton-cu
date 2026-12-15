// SPDX-License-Identifier: LicenseRef-Proprietary

//! Chromium-family classification and conditional accessibility priming.
//!
//! The provider is generic over three closures so tests and the live platform
//! share the same classification, priming and capture sequence.

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AxError, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};

/// Compose classification, priming and capture over injected callbacks.
pub struct ChromiumObservation<C, P, S> {
    classify: C,
    prime: P,
    capture: S,
}

impl<C, P, S> std::fmt::Debug for ChromiumObservation<C, P, S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChromiumObservation")
            .finish_non_exhaustive()
    }
}

impl<C, P, S> ChromiumObservation<C, P, S> {
    /// Create the observation provider from its three callbacks.
    #[must_use]
    pub fn new(classify: C, prime: P, capture: S) -> Self {
        Self {
            classify,
            prime,
            capture,
        }
    }
}

impl<C, P, S> ObservationProvider for ChromiumObservation<C, P, S>
where
    C: Fn(i32) -> AppClassification,
    P: Fn(i32),
    S: Fn(&CaptureRequest) -> Result<AxSnapshot, PlatformError>,
{
    fn read_node_attrs(&self, _node: &NodeRef) -> Result<NodeAttrs, AxError> {
        Ok(NodeAttrs::default())
    }

    fn set_messaging_timeout(&self, _seconds: f32) {}

    fn classify_app(&self, pid: i32) -> AppClassification {
        (self.classify)(pid)
    }

    fn prime_chromium_ax(&self, pid: i32) {
        (self.prime)(pid);
    }

    fn acquire_monitor(&self, _pid: i32) -> Result<(), PlatformError> {
        Ok(())
    }

    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        (self.capture)(request)
    }

    fn readback_capture(&self, _pid: i32, _window_id: Option<u32>) -> Result<(), PlatformError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
