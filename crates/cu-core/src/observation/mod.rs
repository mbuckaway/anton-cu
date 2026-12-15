// SPDX-License-Identifier: LicenseRef-Proprietary

//! Observation-plane contracts shared by the AX, renderer and snapshot layers.
//!
//! [`bounds`] holds the one capture-bound constant set; [`truncation`] holds
//! the truncation reason strings and their insertion ordering.

pub mod binding;
pub mod bounds;
pub mod page;
pub mod render;
pub mod snapshot;
pub mod truncation;
