// SPDX-License-Identifier: LicenseRef-Proprietary

//! The update environment overrides (D-12).
//!
//! Only the three `ANTON_CU_` keys are read through the injected lookup.
//! No legacy vendor-prefixed key and no unsigned-setup override is accepted.

use std::path::PathBuf;

/// The fixture release tree override.
pub const UPDATE_MANIFEST_ENV: &str = "ANTON_CU_UPDATE_MANIFEST";

/// The update state directory override.
pub const UPDATE_STATE_DIR_ENV: &str = "ANTON_CU_UPDATE_STATE_DIR";

/// The user-initiated check suppression flag.
pub const NO_UPDATE_CHECK_ENV: &str = "ANTON_CU_NO_UPDATE_CHECK";

/// The resolved update environment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateEnv {
    /// The fixture release tree, when set.
    pub manifest: Option<PathBuf>,
    /// The state directory override, when set.
    pub state_dir: Option<PathBuf>,
    /// Whether the manual check returns up-to-date without network.
    pub no_check: bool,
}

/// Read the update environment through an injected lookup.
#[must_use]
pub fn update_env(lookup: impl Fn(&str) -> Option<String>) -> UpdateEnv {
    UpdateEnv {
        manifest: env_path(&lookup, UPDATE_MANIFEST_ENV),
        state_dir: env_path(&lookup, UPDATE_STATE_DIR_ENV),
        no_check: lookup(NO_UPDATE_CHECK_ENV).is_some_and(|value| is_truthy(&value)),
    }
}

fn env_path(lookup: &impl Fn(&str) -> Option<String>, key: &str) -> Option<PathBuf> {
    lookup(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn is_truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}
