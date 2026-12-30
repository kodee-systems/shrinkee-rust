use std::time::{Duration, SystemTime};

use crate::error::ApiError;

/// Whether another attempt may succeed.
pub(crate) fn is_transient(error: &ApiError) -> bool {
    match error.code.as_str() {
        "NETWORK_ERROR" => true,
        // The daily cap lifts at the next UTC day: waiting for it inside a call is pointless.
        "DAILY_CAP_REACHED" => false,
        _ => matches!(error.status, 429 | 503),
    }
}

/// The wait before the attempt that follows number `attempt`, counted from 0.
pub(crate) fn delay(error: &ApiError, attempt: u32) -> Duration {
    let asked = error
        .retry_after
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok());
    asked.unwrap_or_else(|| Duration::from_millis(200 << attempt.min(16)))
}

/// A `Retry-After` header as seconds from now, whether it holds a number of seconds or an HTTP date.
pub(crate) fn seconds(header: &str) -> Option<f64> {
    let header = header.trim();
    if header.bytes().all(|byte| byte.is_ascii_digit()) {
        return header.parse::<u32>().ok().map(f64::from);
    }
    let date = httpdate::parse_http_date(header).ok()?;
    let wait = date.duration_since(SystemTime::now()).unwrap_or_default();
    Some(wait.as_secs_f64())
}
