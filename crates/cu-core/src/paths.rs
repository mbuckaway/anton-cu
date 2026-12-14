// SPDX-License-Identifier: LicenseRef-Proprietary

//! The state path seam.

use std::path::PathBuf;

/// Resolve the state and runtime paths.
///
/// The service keeps the state root and the runtime files under it. Tests
/// inject a fake, so no test writes to the real state directory.
pub trait Paths {
    /// Return the state root directory.
    fn state_root(&self) -> PathBuf;

    /// Return the runtime socket path.
    fn runtime_socket(&self) -> PathBuf;
}
