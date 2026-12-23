// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/transport/RestTransport.ts

//! After a 429 the same request is not sent again before its time.

use super::Reply;
use crate::timers::now;
use std::cell::RefCell;
use std::collections::HashMap;
use view::Str;

#[derive(Clone)]
pub(super) struct Wait {
    pub until: f64,
    pub message: Option<Str>,
    pub code: Option<Str>,
}

thread_local! { static WAITS: RefCell<HashMap<String, Wait>> = RefCell::default(); }

pub(super) fn waiting(key: &str) -> Option<Wait> {
    WAITS.with_borrow_mut(|waits| {
        waits.retain(|_, wait| wait.until > now());
        waits.get(key).cloned()
    })
}

/// Answers how many milliseconds to wait.
pub(super) fn note(key: Option<&str>, reply: &Reply) -> f64 {
    let after = reply.retry_after().filter(|seconds| *seconds > 0.0);
    let reset = reply.header("x-ratelimit-reset-after").and_then(|text| text.trim().parse::<f64>().ok()).filter(|seconds| *seconds > 0.0);
    let Some(key) = key else { return reply.retry_after().unwrap_or(1.0) * 1000.0 };
    let ms = reset.or(after).unwrap_or(1.0) * 1000.0;
    let body = reply.json();
    let text = |name: &str| body.as_ref()?.get(name)?.as_str().map(|text| Str::from(text.to_string()));
    WAITS.with_borrow_mut(|waits| waits.insert(key.into(), Wait { until: now() + ms, message: text("message"), code: text("code") }));
    ms
}

pub(super) fn clear() {
    WAITS.take();
}

impl Wait {
    pub fn left(&self) -> f64 {
        (self.until - now()).max(0.0)
    }

    /// What the server would answer.
    pub fn reply(&self) -> Reply {
        let left = self.left() / 1000.0;
        let message = self.message.clone().unwrap_or_else(|| "Too many requests. Try again later.".into());
        let mut body = serde_json::json!({"message": *message, "retry_after": left, "global": false});
        if let Some(code) = &self.code {
            body["code"] = (**code).into();
        }
        let headers = [("retry-after".into(), left.ceil().to_string()), ("content-type".into(), "application/json".into())].into();
        Reply { status: 429, headers, text: body.to_string().into(), blob: None }
    }
}
