// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/RetryAfterUtils.ts

use host::http::Error;

fn seconds(value: f64) -> Option<f64> {
    (value.is_finite() && value > 0.0).then_some(value)
}

/// `details.retry.after_seconds`, then `retry_after`, then the headers.
fn resolve_retry_after_seconds(error: &Error) -> Option<f64> {
    let body = error.body.as_ref();
    let nested = body.and_then(|body| body.pointer("/details/retry/after_seconds")?.as_f64()).and_then(seconds);
    let direct = || body.and_then(|body| body.get("retry_after")?.as_f64()).and_then(seconds);
    let reply = error.reply.as_ref();
    let header = || reply.and_then(|reply| reply.retry_after()).and_then(seconds);
    let reset = || reply.and_then(|reply| reply.header("x-ratelimit-reset-after")?.trim().parse().ok()).and_then(seconds);
    nested.or_else(direct).or_else(header).or_else(reset)
}

pub fn resolve_retry_after_ms(error: &Error) -> Option<f64> {
    let ms = (resolve_retry_after_seconds(error)? * 1000.0).ceil();
    (ms <= 9_007_199_254_740_991.0).then_some(ms)
}

/// Whole seconds for a dialog.
pub(crate) fn resolve_retry_after_whole_seconds(error: &Error) -> Option<f64> {
    resolve_retry_after_ms(error).map(|ms| (ms / 1000.0).ceil())
}

#[cfg(test)]
mod tests {
    use super::*;
    use host::http::Reply;
    use serde_json::json;

    #[test]
    fn the_first_place_that_says_how_long() {
        let of = |body, headers: &[(&str, &str)]| {
            let mut reply = Reply::of(429, body);
            reply.headers.extend(headers.iter().map(|(name, value)| (name.to_string(), value.to_string())));
            resolve_retry_after_ms(&Error::from_reply(reply))
        };
        assert_eq!(of(json!({"details": {"retry": {"after_seconds": 1.2345}}, "retry_after": 9}), &[]), Some(1235.0));
        assert_eq!(of(json!({"details": {"retry": {"after_seconds": 0}}, "retry_after": 9}), &[]), Some(9000.0));
        assert_eq!(of(json!({}), &[("retry-after", "3"), ("x-ratelimit-reset-after", "4")]), Some(3000.0));
        assert_eq!(of(json!({"retry_after": -1}), &[("x-ratelimit-reset-after", "0.5")]), Some(500.0));
        assert_eq!(of(json!({}), &[]), None);
    }
}
