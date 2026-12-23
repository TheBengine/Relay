// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/InteractionRequestUtils.ts and InteractionErrorHandling.tsx

use super::dm_action_error::show_dm_action_error_modal;
use super::retry_after_utils::resolve_retry_after_ms;
use crate::slots::{self, Toast};
use crate::user::account_limit_utils::show_account_limited_modal;
use crate::user::account_tier_prompt::prompt_for_account_tier;
use base::constants::api_error_codes::api_error_codes;
use base::Str;
use host::http::{Error, Request};
use host::log::Logger;
use host::timers::Timer;
use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::rc::Rc;
use std::task::{Poll, Waker};

const LOGGER: Logger = Logger::new("InteractionRequest");
const MAX_RETRIES: u32 = 3;

/// `sessionQuery()`: tells the server which window it was, so that this one is not told of it again.
pub fn with_session_query(request: Request) -> Request {
    request.query_if("session_id", host::gateway::connection().session_id.get_untracked())
}

/// Unlike `host::timers::sleep` it takes its time in tests as well.
async fn wait(ms: f64) {
    let done = Rc::new((Cell::new(false), RefCell::new(None::<Waker>)));
    let over = done.clone();
    let _timer = Timer::after(ms, move || {
        over.0.set(true);
        let waiting = over.1.take();
        waiting.into_iter().for_each(Waker::wake);
    });
    poll_fn(|context| {
        if done.0.get() {
            return Poll::Ready(());
        }
        done.1.replace(Some(context.waker().clone()));
        Poll::Pending
    })
    .await
}

/// Tries again, at most three times, when the server says that it was asked too often.
pub async fn retry_with_exponential_backoff<T, F>(func: impl Fn() -> F) -> Result<T, Error>
where
    F: Future<Output = Result<T, Error>>,
{
    let mut attempts = 0;
    loop {
        let error = match func().await {
            Err(error) if error.status == 429 => error,
            result => return result,
        };
        if attempts >= MAX_RETRIES {
            LOGGER.error(format!("Operation failed after {MAX_RETRIES} attempts: {error}"));
            return Err(error);
        }
        let backoff_time = f64::from(1000 << attempts).max(resolve_retry_after_ms(&error).unwrap_or(0.0));
        attempts += 1;
        LOGGER.debug(format!("Rate limited, retrying in {backoff_time}ms (attempt {attempts}/{MAX_RETRIES})"));
        wait(backoff_time).await;
    }
}

/// Whether the person may not do this at all; then they have been told.
pub fn handle_interaction_access_error(error: &Error, timed_out_message: Str) -> bool {
    if prompt_for_account_tier(error, None) {
        return true;
    }
    if error.status != 403 {
        return false;
    }
    match error.code.as_deref().unwrap_or_default() {
        api_error_codes::FEATURE_TEMPORARILY_DISABLED => slots::FEATURE_TEMPORARILY_DISABLED.call(()),
        api_error_codes::ACCOUNT_LIMITED => show_account_limited_modal(error.message.clone()),
        api_error_codes::NEW_CONVERSATIONS_LIMITED => show_dm_action_error_modal(error),
        api_error_codes::COMMUNICATION_DISABLED => slots::TOAST.call(Toast { kind: "info", text: timed_out_message }),
        _ => return false,
    }
    true
}
