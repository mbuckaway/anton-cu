// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared result envelopes and permission metadata.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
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

/// A recovered 0.7.10 `error_code` value (U-19).
///
/// The catalogue is not proven exhaustive (`complete=false`), so unknown
/// strings stay representable through [`ErrorCode::Unknown`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCode {
    /// The UDS hello rejection code.
    Unauthorized,
    /// The UDS malformed-request code.
    InvalidRequest,
    /// The UDS context-menu-owner resolution failure code.
    InvalidMenuOwner,
    /// The UDS duplicate in-flight request code.
    DuplicateRequest,
    /// The UDS unknown-request cancel code.
    RequestNotFound,
    /// The UDS deadline gate or expiry code.
    DeadlineExceeded,
    /// The UDS approval-token refusal code.
    ApprovalRequired,
    /// The UDS cancel and interruption code.
    Cancelled,
    /// The over-limit response fallback code.
    ResponseTooLarge,
    /// The UDS connection-close reason code.
    Disconnected,
    /// The Computer app access refusal code.
    FeatureDisabled,
    /// The system-state decode failure code.
    InvalidArguments,
    /// The system-state unresolved target code.
    TargetNotFound,
    /// The system-state unavailable observer code.
    ObserverUnavailable,
    /// The system-state subscription capacity code.
    SubscriptionCapacity,
    /// The system-state missing subscription code.
    SubscriptionNotFound,
    /// A window reference that is no longer available.
    StaleWindow,
    /// A missing-permission failure that carries a recovery record.
    PermissionRequired,
    /// A target blocked by an attached child sheet.
    NativeSheetGuard,
    /// An error code outside the recovered catalogue.
    Unknown(String),
}

impl ErrorCode {
    /// The 19 recovered `error_code` values in fixture order.
    pub const ALL: [Self; 19] = [
        Self::Unauthorized,
        Self::InvalidRequest,
        Self::InvalidMenuOwner,
        Self::DuplicateRequest,
        Self::RequestNotFound,
        Self::DeadlineExceeded,
        Self::ApprovalRequired,
        Self::Cancelled,
        Self::ResponseTooLarge,
        Self::Disconnected,
        Self::FeatureDisabled,
        Self::InvalidArguments,
        Self::TargetNotFound,
        Self::ObserverUnavailable,
        Self::SubscriptionCapacity,
        Self::SubscriptionNotFound,
        Self::StaleWindow,
        Self::PermissionRequired,
        Self::NativeSheetGuard,
    ];

    /// Return the wire string for this code.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::InvalidRequest => "invalid_request",
            Self::InvalidMenuOwner => "invalid_menu_owner",
            Self::DuplicateRequest => "duplicate_request",
            Self::RequestNotFound => "request_not_found",
            Self::DeadlineExceeded => "deadline_exceeded",
            Self::ApprovalRequired => "approval_required",
            Self::Cancelled => "cancelled",
            Self::ResponseTooLarge => "response_too_large",
            Self::Disconnected => "disconnected",
            Self::FeatureDisabled => "feature_disabled",
            Self::InvalidArguments => "invalid_arguments",
            Self::TargetNotFound => "target_not_found",
            Self::ObserverUnavailable => "observer_unavailable",
            Self::SubscriptionCapacity => "subscription_capacity",
            Self::SubscriptionNotFound => "subscription_not_found",
            Self::StaleWindow => "stale_window",
            Self::PermissionRequired => "permission_required",
            Self::NativeSheetGuard => "native_sheet_guard",
            Self::Unknown(code) => code,
        }
    }

    /// Parse a wire string into a recovered code or [`ErrorCode::Unknown`].
    #[must_use]
    pub fn from_wire(value: &str) -> Self {
        match value {
            "unauthorized" => Self::Unauthorized,
            "invalid_request" => Self::InvalidRequest,
            "invalid_menu_owner" => Self::InvalidMenuOwner,
            "duplicate_request" => Self::DuplicateRequest,
            "request_not_found" => Self::RequestNotFound,
            "deadline_exceeded" => Self::DeadlineExceeded,
            "approval_required" => Self::ApprovalRequired,
            "cancelled" => Self::Cancelled,
            "response_too_large" => Self::ResponseTooLarge,
            "disconnected" => Self::Disconnected,
            "feature_disabled" => Self::FeatureDisabled,
            "invalid_arguments" => Self::InvalidArguments,
            "target_not_found" => Self::TargetNotFound,
            "observer_unavailable" => Self::ObserverUnavailable,
            "subscription_capacity" => Self::SubscriptionCapacity,
            "subscription_not_found" => Self::SubscriptionNotFound,
            "stale_window" => Self::StaleWindow,
            "permission_required" => Self::PermissionRequired,
            "native_sheet_guard" => Self::NativeSheetGuard,
            other => Self::Unknown(other.to_owned()),
        }
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(Self::from_wire(&value))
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
