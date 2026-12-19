// SPDX-License-Identifier: LicenseRef-Proprietary

// @generated from artifacts/kimicu-uds-protocol.json; do not edit by hand.

//! Golden wire-key mapping generated from the committed protocol artifact.

/// Each protocol message field as `(message, source, wire)`.
#[rustfmt::skip]
pub const MESSAGE_FIELDS: &[(&str, &str, &str)] = &[
    ("RuntimeAttachment", "byteLength", "byte_length"),
    ("RuntimeAttachment", "dataBase64", "data_base64"),
    ("RuntimeAttachment", "id", "id"),
    ("RuntimeAttachment", "mimeType", "mime_type"),
    ("RuntimeAttachment", "sha256", "sha256"),
    ("RuntimeCancelRequest", "requestID", "request_id"),
    ("RuntimeCancelRequest", "sessionID", "session_id"),
    ("RuntimeCapabilities", "foregroundFallbackSupported", "foreground_fallback_supported"),
    ("RuntimeCapabilities", "foregroundRequired", "foreground_required"),
    ("RuntimeCapabilities", "inputMode", "input_mode"),
    ("RuntimeCapabilities", "movesRealPointer", "moves_real_pointer"),
    ("RuntimeCapabilities", "supportsAttachments", "supports_attachments"),
    ("RuntimeCapabilities", "supportsCancellation", "supports_cancellation"),
    ("RuntimeCapabilities", "supportsObservationContexts", "supports_observation_contexts"),
    ("RuntimeCapabilities", "supportsSnapshotBinding", "supports_snapshot_binding"),
    ("RuntimeCapabilities", "supportsStateDiff", "supports_state_diff"),
    ("RuntimeHelloRequest", "clientName", "client_name"),
    ("RuntimeHelloRequest", "clientVersion", "client_version"),
    ("RuntimeHelloRequest", "protocolName", "protocol_name"),
    ("RuntimeHelloRequest", "versions", "versions"),
    ("RuntimeHelloResponse", "capabilities", "capabilities"),
    ("RuntimeHelloResponse", "protocolName", "protocol_name"),
    ("RuntimeHelloResponse", "runtimeVersion", "runtime_version"),
    ("RuntimeHelloResponse", "sessionID", "session_id"),
    ("RuntimeHelloResponse", "version", "version"),
    ("RuntimeInvokeRequest", "approvalToken", "approval_token"),
    ("RuntimeInvokeRequest", "arguments", "arguments"),
    ("RuntimeInvokeRequest", "deadlineMS", "deadline_ms"),
    ("RuntimeInvokeRequest", "method", "method"),
    ("RuntimeInvokeRequest", "requestID", "request_id"),
    ("RuntimeInvokeRequest", "sessionID", "session_id"),
    ("RuntimeInvokeResponse", "attachments", "attachments"),
    ("RuntimeInvokeResponse", "error", "error"),
    ("RuntimeInvokeResponse", "errorCode", "error_code"),
    ("RuntimeInvokeResponse", "meta", "meta"),
    ("RuntimeInvokeResponse", "ok", "ok"),
    ("RuntimeInvokeResponse", "requestID", "request_id"),
    ("RuntimeInvokeResponse", "value", "value"),
];

/// The wire capability keys observed in the protocol artifact.
#[rustfmt::skip]
pub const CAPABILITY_KEYS: &[&str] = &[
    "attachments",
    "context_menu_handoff",
    "foreground_fallback_supported",
    "moves_real_pointer",
    "observation_contexts",
    "requires_approval_token",
    "snapshot_binding",
    "state_diff",
    "supports_app_policy",
    "supports_audio_recording",
    "supports_cancellation",
    "supports_plain_text_paste",
    "supports_rich_paste",
    "supports_window_objects",
];

/// The `hello` reply wire fields observed in the protocol artifact.
#[rustfmt::skip]
pub const HANDSHAKE_REPLY_FIELDS: &[&str] = &[
    "protocol",
    "version",
    "runtime_version",
    "session_id",
    "observation_context",
    "methods",
    "capabilities",
    "context_menu_owner",
    "service_identity",
];
