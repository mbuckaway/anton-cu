// SPDX-License-Identifier: LicenseRef-Proprietary

//! The single configuration environment-read seam.

/// Read one environment variable value.
///
/// This helper is the only place the workspace reads a process environment
/// variable, so the clippy `disallowed-methods` gate keeps every other call
/// site visible.
///
/// # Panics
///
/// Panic only if the process environment cannot be read at all.
#[must_use]
#[expect(
    clippy::disallowed_methods,
    reason = "the single configuration environment read seam"
)]
pub fn env_value(key: &str) -> Option<String> {
    std::env::var(key).ok()
}
