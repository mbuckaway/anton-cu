// SPDX-License-Identifier: LicenseRef-Proprietary

//! A deterministic platform fake for tests.
//!
//! The fake is compiled under `cfg(test)` and behind the `test-platform`
//! feature. It returns fixed answers and touches no hardware.

use std::path::PathBuf;
use std::time::Duration;

use crate::clock::Clock;
use crate::paths::Paths;
use crate::platform::{
    AppId, Capture, Frame, Input, InputEvent, Observation, PeerIdentity, PermissionStatus,
    Permissions, PlatformError, ProcessAndWindows, SecurityAndInstallation, Snapshot,
};

/// Hold deterministic answers for every platform trait.
#[derive(Debug, Default, Clone, Copy)]
pub struct TestPlatform;

impl TestPlatform {
    /// Create the fake.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Observation for TestPlatform {
    fn snapshot(&self, _app: &AppId) -> Result<Snapshot, PlatformError> {
        Ok(Snapshot { node_count: 1 })
    }
}

impl Capture for TestPlatform {
    fn capture(&self, _app: &AppId) -> Result<Frame, PlatformError> {
        Ok(Frame {
            bytes: vec![0xFF, 0xD8],
        })
    }
}

impl Input for TestPlatform {
    fn post_event(&self, _app: &AppId, _event: &InputEvent) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl Permissions for TestPlatform {
    fn status(&self) -> PermissionStatus {
        PermissionStatus {
            accessibility: true,
            screen_recording: true,
        }
    }
}

impl ProcessAndWindows for TestPlatform {
    fn running_apps(&self) -> Result<Vec<AppId>, PlatformError> {
        Ok(vec![AppId::new("com.example.app")])
    }
}

impl SecurityAndInstallation for TestPlatform {
    fn verify_peer(&self, _token: &[u8; 32]) -> Result<PeerIdentity, PlatformError> {
        Ok(PeerIdentity { pid: 42 })
    }
}

impl Clock for TestPlatform {
    fn now(&self) -> Duration {
        Duration::from_millis(500)
    }
}

impl Paths for TestPlatform {
    fn state_root(&self) -> PathBuf {
        PathBuf::from("/tmp/anton-cu-state")
    }

    fn runtime_socket(&self) -> PathBuf {
        PathBuf::from("/tmp/anton-cu-state/runtime.sock")
    }
}

#[cfg(test)]
mod tests;
