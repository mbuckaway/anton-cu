// SPDX-License-Identifier: LicenseRef-Proprietary

//! The monotonic clock seam.

use std::time::Duration;

/// Read the monotonic clock.
///
/// The service measures deadlines and the watchdog interval with this clock.
/// Tests inject a fake, so no test waits in real time.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait Clock {
    /// Return the monotonic time since an unspecified origin.
    fn now(&self) -> Duration;
}
