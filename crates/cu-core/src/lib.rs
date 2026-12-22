// SPDX-License-Identifier: LicenseRef-Proprietary

//! Platform-independent contracts for the Anton-CU service.
//!
//! The crate holds the platform seam: six core traits whose signatures use no
//! macOS type. They live in [`platform`], with
//! [`platform::ObservationProvider`] extending the observation seam;
//! [`clock::Clock`] and [`paths::Paths`] hold the utility traits. `cu-macos`
//! implements the traits and `cu-service` composes them. The crate links no
//! platform framework.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

pub mod access;
pub mod admission;
pub mod agentconfig;
pub mod attachment;
pub mod clock;
pub mod config;
pub mod error;
pub mod input;
pub mod observation;
pub mod paths;
pub mod platform;
pub mod record;
pub mod result;
pub mod screenshot;
#[cfg(any(test, feature = "test-platform"))]
pub mod test_platform;
pub mod tools;
pub mod uds;
pub mod update;

#[cfg(test)]
mod tests;
