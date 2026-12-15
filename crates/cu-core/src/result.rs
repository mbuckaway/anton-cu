// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared result metadata carried by permission failures.

use serde::{Deserialize, Serialize};

/// Tell the caller which permission is missing and how to grant it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRecovery {
    /// The missing permission name.
    pub permission: String,
    /// The System Settings pane URL that grants the permission.
    pub entrypoint: String,
    /// How long the caller should wait before retrying.
    pub retry_after: String,
}

impl PermissionRecovery {
    /// Return the recovery record for Accessibility.
    #[must_use]
    pub fn accessibility() -> Self {
        Self {
            permission: "accessibility".to_owned(),
            entrypoint:
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
                    .to_owned(),
            retry_after: "1".to_owned(),
        }
    }

    /// Return the recovery record for Screen Recording.
    #[must_use]
    pub fn screen_recording() -> Self {
        Self {
            permission: "screenRecording".to_owned(),
            entrypoint:
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
                    .to_owned(),
            retry_after: "1".to_owned(),
        }
    }
}
