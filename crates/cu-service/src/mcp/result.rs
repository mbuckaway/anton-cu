// SPDX-License-Identifier: MIT

//! JSON-RPC response encoding and the tool-versus-transport result mapping.
//!
//! A UDS reply that carries a `value` is a tool result: even `ok:false`
//! failures inside the value are returned as a JSON-RPC result. A refusal
//! envelope without a `value` is a transport error and becomes a JSON-RPC
//! error object.

use cu_core::attachment::Attachment;
use serde_json::{Value, json};

use super::client::ClientError;

/// The JSON-RPC 2.0 parse-error code.
pub const RPC_PARSE_ERROR: i64 = -32700;

/// The JSON-RPC 2.0 invalid-request code.
pub const RPC_INVALID_REQUEST: i64 = -32600;

/// The JSON-RPC 2.0 method-not-found code.
pub const RPC_METHOD_NOT_FOUND: i64 = -32601;

/// The JSON-RPC 2.0 invalid-params code.
pub const RPC_INVALID_PARAMS: i64 = -32602;

/// The JSON-RPC server-error code used for UDS transport refusals.
pub const RPC_TRANSPORT_ERROR: i64 = -32000;

/// The tool error code for malformed MCP arguments.
pub const ERROR_CODE_INVALID_ARGUMENTS: &str = "invalid_arguments";

/// The tool error text for non-object MCP arguments.
pub const ERROR_MALFORMED_ARGUMENTS: &str = "bad args: arguments must be an object";

/// One JSON-RPC error object.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl RpcError {
    /// Build an error with `code` and `message`.
    #[must_use]
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// Attach a `data` value.
    #[must_use]
    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    /// Return the numeric JSON-RPC error code.
    #[must_use]
    pub fn code(&self) -> i64 {
        self.code
    }

    /// Return the error message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Return the optional data value.
    #[must_use]
    pub fn data(&self) -> Option<&Value> {
        self.data.as_ref()
    }

    /// Map a UDS client error to a JSON-RPC transport error.
    #[must_use]
    pub fn from_client(error: &ClientError) -> Self {
        Self::new(RPC_TRANSPORT_ERROR, error.message())
            .with_data(json!({"error_code": error.code()}))
    }

    /// Encode the error object.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("code".to_owned(), json!(self.code));
        map.insert("message".to_owned(), json!(self.message));
        if let Some(data) = &self.data {
            map.insert("data".to_owned(), data.clone());
        }
        Value::Object(map)
    }
}

/// Build one JSON-RPC success response value.
#[must_use]
pub fn success_response(id: &Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

/// Build one JSON-RPC error response value.
#[must_use]
pub fn error_response(id: &Value, error: &RpcError) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": error.to_value(),
    })
}

/// Build the tool error object returned for malformed MCP arguments.
#[must_use]
pub fn malformed_arguments() -> Value {
    json!({
        "ok": false,
        "error": ERROR_MALFORMED_ARGUMENTS,
        "error_code": ERROR_CODE_INVALID_ARGUMENTS,
    })
}

/// Wrap one tool payload in the MCP `CallToolResult` envelope.
///
/// `content` carries one `text` block whose text is the compact JSON of the
/// payload; `isError` mirrors a failed tool payload (`ok: false`). A payload
/// without an `ok` field (a non-object value) is reported as not an error.
#[must_use]
pub fn call_tool_result(payload: Value) -> Value {
    let is_error = payload.get("ok").and_then(Value::as_bool) == Some(false);
    let text = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_owned());
    json!({
        "content": [{"type": "text", "text": text}],
        "isError": is_error,
    })
}

/// One tool reply: the tool `value` plus the envelope attachments.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolReply {
    /// The tool result value.
    pub value: Value,
    /// The attachments carried by the UDS result envelope.
    pub attachments: Vec<Attachment>,
}

impl ToolReply {
    /// Build a reply with a value and no attachments.
    #[must_use]
    pub fn value_only(value: Value) -> Self {
        Self {
            value,
            attachments: Vec::new(),
        }
    }

    /// Build the MCP tool result: the payload with any attachments folded in,
    /// wrapped in the `CallToolResult` envelope ([`call_tool_result`]).
    ///
    /// A reply with attachments adds an `attachments` key to an object value,
    /// or wraps a non-object value as `{"value": ..., "attachments": [...]}`;
    /// the folded payload is the `text` block of the envelope.
    #[must_use]
    pub fn into_mcp_result(self) -> Value {
        call_tool_result(self.with_attachments())
    }

    /// Fold the envelope attachments into the tool payload.
    fn with_attachments(self) -> Value {
        if self.attachments.is_empty() {
            return self.value;
        }
        let attachments = serde_json::to_value(&self.attachments).unwrap_or(Value::Null);
        match self.value {
            Value::Object(mut map) => {
                map.insert("attachments".to_owned(), attachments);
                Value::Object(map)
            }
            other => json!({"value": other, "attachments": attachments}),
        }
    }
}

impl PartialEq<Value> for ToolReply {
    fn eq(&self, other: &Value) -> bool {
        self.value == *other
    }
}

/// Read the envelope attachments, ignoring a malformed array.
fn envelope_attachments(reply: &Value) -> Vec<Attachment> {
    let Some(items) = reply.get("attachments").and_then(Value::as_array) else {
        return Vec::new();
    };
    serde_json::from_value(Value::Array(items.clone())).unwrap_or_default()
}

/// Map one UDS reply envelope to the tool reply or a transport error.
///
/// # Errors
///
/// Return [`ClientError`] when the reply has no `value`; a refusal envelope
/// carries its `error_code` and `error`, and a reply with no failure fields
/// is reported as `invalid_response`.
pub fn map_envelope(reply: Value) -> Result<ToolReply, ClientError> {
    if let Some(value) = reply.get("value") {
        return Ok(ToolReply {
            value: value.clone(),
            attachments: envelope_attachments(&reply),
        });
    }
    match reply.get("ok").and_then(Value::as_bool) {
        Some(false) => {
            let code = reply
                .get("error_code")
                .and_then(Value::as_str)
                .unwrap_or("invalid_request");
            let message = reply
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("runtime request rejected");
            Err(ClientError::service(code, message))
        }
        _ => Err(ClientError::service(
            "invalid_response",
            "runtime reply contained no value",
        )),
    }
}

#[cfg(test)]
mod tests;
