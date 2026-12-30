use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde_json::{Map, Value};

use crate::limits::MAX_FILE_BYTES;
use crate::retry;

/// A call that failed, or one failed file of [`Client::process_many`](crate::Client::process_many).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ApiError {
    /// The HTTP status, or 0 when no response arrived.
    pub status: u16,
    /// The error code, for example `HTTP_INVALID_IMAGE`.
    pub code: String,
    /// What went wrong.
    pub message: String,
    /// The details of the error. Empty when there are none.
    pub details: Map<String, Value>,
    /// The seconds the API asked to wait, when it did.
    pub retry_after: Option<f64>,
    /// The ID of the request. Include it when you contact support.
    pub request_id: Option<String>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

impl ApiError {
    pub(crate) fn new(status: u16, code: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
            details: Map::new(),
            retry_after: None,
            request_id: None,
        }
    }

    /// An input or an option that is refused before a request.
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(400, "INVALID_REQUEST", message)
    }

    pub(crate) fn network(cause: impl std::fmt::Display) -> Self {
        Self::new(0, "NETWORK_ERROR", cause.to_string())
    }

    pub(crate) fn too_large(size: u64) -> Self {
        let mut error = Self::new(413, "HTTP_LIMIT_EXCEEDED", "File exceeds 50 MiB");
        error.details.insert("limit_bytes".into(), MAX_FILE_BYTES.into());
        error.details.insert("size_bytes".into(), size.into());
        error.details.insert("local".into(), true.into());
        error
    }

    /// The error of a response whose status is not 200.
    pub(crate) fn from_response(status: u16, headers: &HeaderMap, body: &[u8]) -> Self {
        let payload: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        let error = &payload["error"];
        let message = error["message"].as_str().map(str::to_string);
        let code = error["code"].as_str().unwrap_or("HTTP_ERROR");
        let mut failure = Self::new(status, code, message.unwrap_or_else(|| describe(status, body)));
        failure.details = error["details"].as_object().cloned().unwrap_or_default();
        failure.retry_after = header(headers, RETRY_AFTER.as_str()).and_then(|value| retry::seconds(&value));
        failure.request_id = header(headers, "x-request-id");
        failure
    }

    /// True when every other file of a run would fail in the same way.
    pub(crate) fn is_fatal(&self) -> bool {
        matches!(self.status, 401..=403) || self.code == "DAILY_CAP_REACHED"
    }

    /// The error of a file that was not sent because of the fatal error `cause`.
    pub(crate) fn aborted_after(cause: &Self) -> Self {
        let mut error = Self::new(cause.status, "ABORTED_AFTER_FATAL", "Stopped after a fatal error");
        error.details.insert("code".into(), cause.code.clone().into());
        error.details.insert("message".into(), cause.message.clone().into());
        error.details.insert("status".into(), cause.status.into());
        error.details.insert("details".into(), cause.details.clone().into());
        error
            .details
            .insert("requestId".into(), cause.request_id.clone().into());
        error
    }
}

pub(crate) fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name)?.to_str().ok().map(str::to_string)
}

/// For an answer that is not the API's own JSON, such as a proxy page: its first words.
fn describe(status: u16, body: &[u8]) -> String {
    let text = String::from_utf8_lossy(&body[..body.len().min(2000)]);
    let mut plain = String::new();
    let mut in_tag = false;
    for character in text.chars() {
        match character {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                plain.push(' ');
            }
            _ if !in_tag => plain.push(character),
            _ => {}
        }
    }
    let words = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown: String = words.chars().take(120).collect();
    if shown.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {shown}")
    }
}
