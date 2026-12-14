// SPDX-License-Identifier: LicenseRef-Proprietary

//! Platform-independent contracts for the Anton-CU service.
//!
//! The crate holds the platform seam: eight traits whose signatures use no
//! macOS type. `cu-macos` implements the traits and `cu-service` composes them.
//! The crate links no platform framework.

#![forbid(unsafe_code)]

pub mod clock;
pub mod paths;
pub mod platform;
#[cfg(any(test, feature = "test-platform"))]
pub mod test_platform;
pub mod uds;

#[cfg(test)]
mod tests;
