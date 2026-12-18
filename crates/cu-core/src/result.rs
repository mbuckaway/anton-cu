// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared result envelopes and permission metadata.

use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// Hold the shared tool result envelope.
///
/// The coding keys match the 0.7.10 `ServiceIPC.OkResult` Codable keys. Nil
/// optionals are omitted from JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkResult {
    /// The stable failure discriminator, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// The permission recovery record, when a permission gate refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<PermissionRecovery>,
    /// The Accessibility API error code, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ax_error: Option<i32>,
    /// Whether the call executed without a typed failure.
    pub ok: bool,
    /// The failure text, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The editor-write diagnosis payload, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor_write_diagnosis: Option<Value>,
    /// The selected text, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_text: Option<String>,
    /// Whether the target was occluded, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occluded: Option<bool>,
    /// Whether a postcondition was positively observed, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    /// The follow-up verification channel, when required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_required: Option<String>,
    /// The qualitative outcome, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// The human-readable message, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The delivery backend, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_backend: Option<String>,
    /// Whether the frontmost app changed, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground_changed: Option<bool>,
    /// Whether the user intervened, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_intervened: Option<bool>,
    /// The target window id, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<i64>,
    /// Whether the primary window became ready, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_ready: Option<bool>,
    /// Whether an already-running app was reused, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused_existing: Option<bool>,
}

#[cfg(test)]
mod tests;
