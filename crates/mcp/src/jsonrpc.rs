// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimal JSON-RPC 2.0 helpers shared by the client and the mock server tests.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The JSON-RPC version string.
pub const VERSION: &str = "2.0";

/// Invalid JSON was received.
pub const PARSE_ERROR: i64 = -32700;
/// The JSON was valid but not a valid request object.
pub const INVALID_REQUEST: i64 = -32600;
/// The requested method does not exist.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// The method's parameters were invalid.
pub const INVALID_PARAMS: i64 = -32602;
/// The server hit an internal error.
pub const INTERNAL_ERROR: i64 = -32603;

/// An outgoing JSON-RPC request with a numeric id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Always [`VERSION`].
    pub jsonrpc: String,
    /// Correlates the request with its response.
    pub id: i64,
    /// Method name, e.g. `tools/list`.
    pub method: String,
    /// Method parameters, omitted when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl Request {
    /// Creates a request.
    #[must_use]
    pub fn new(id: i64, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: VERSION.to_owned(),
            id,
            method: method.into(),
            params,
        }
    }
}

/// An outgoing JSON-RPC notification (a request without an id).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    /// Always [`VERSION`].
    pub jsonrpc: String,
    /// Method name, e.g. `notifications/initialized`.
    pub method: String,
    /// Method parameters, omitted when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl Notification {
    /// Creates a notification.
    #[must_use]
    pub fn new(method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: VERSION.to_owned(),
            method: method.into(),
            params,
        }
    }
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    /// Numeric error code.
    pub code: i64,
    /// Human-readable error message.
    pub message: String,
    /// Optional structured error data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// A JSON-RPC response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// Always [`VERSION`].
    pub jsonrpc: String,
    /// Echoes the request id, which may be a number, string, or null.
    pub id: Value,
    /// Present on success.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Present on failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl Response {
    /// Parses a response, returning `None` for anything that is not a response.
    #[must_use]
    pub fn parse(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object.get("id")?;
        if !object.contains_key("result") && !object.contains_key("error") {
            return None;
        }
        serde_json::from_value(value.clone()).ok()
    }

    /// Returns the result or the error carried by the response.
    pub fn into_result(self) -> Result<Value, RpcError> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.result.unwrap_or(Value::Null)),
        }
    }
}

/// Builds a successful response object.
#[must_use]
pub fn success_value(id: Value, result: Value) -> Value {
    json!({"jsonrpc": VERSION, "id": id, "result": result})
}

/// Builds an error response object.
#[must_use]
pub fn error_value(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": VERSION,
        "id": id,
        "error": {"code": code, "message": message.into()}
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_serializes_with_parameters() {
        let request = Request::new(7, "tools/list", Some(json!({"cursor": "abc"})));
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(
            value,
            json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "tools/list",
                "params": {"cursor": "abc"}
            })
        );
    }

    #[test]
    fn request_omits_absent_parameters() {
        let request = Request::new(1, "ping", None);
        let value = serde_json::to_value(&request).unwrap();
        assert!(value.get("params").is_none());
    }

    #[test]
    fn notification_has_no_id() {
        let notification = Notification::new("notifications/initialized", Some(json!({})));
        let value = serde_json::to_value(&notification).unwrap();
        assert!(value.get("id").is_none());
        assert_eq!(value["method"], "notifications/initialized");
    }

    #[test]
    fn parses_successful_response() {
        let value = json!({"jsonrpc": "2.0", "id": 1, "result": {"tools": []}});
        let response = Response::parse(&value).expect("response");
        assert_eq!(response.into_result().unwrap(), json!({"tools": []}));
    }

    #[test]
    fn parses_error_response() {
        let value = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "error": {"code": -32601, "message": "method not found"}
        });
        let response = Response::parse(&value).expect("response");
        let error = response.into_result().unwrap_err();
        assert_eq!(error.code, METHOD_NOT_FOUND);
        assert_eq!(error.message, "method not found");
    }

    #[test]
    fn non_response_values_are_rejected() {
        assert!(Response::parse(&json!({"jsonrpc": "2.0", "id": 1})).is_none());
        assert!(Response::parse(&json!({"jsonrpc": "2.0", "method": "x"})).is_none());
    }

    #[test]
    fn response_helpers_have_the_expected_shape() {
        assert_eq!(
            success_value(json!(3), json!({})),
            json!({"jsonrpc": "2.0", "id": 3, "result": {}})
        );
        assert_eq!(
            error_value(json!(3), METHOD_NOT_FOUND, "nope"),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "error": {"code": -32601, "message": "nope"}
            })
        );
    }
}
