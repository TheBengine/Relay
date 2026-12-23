// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/RateLimitedConfirmModal.tsx

use super::rate_limit_duration::{format_rate_limit_duration, RATE_LIMITED_DURATION_BODY};
use crate::awaiting::user_area::ConfirmModal;
use base::{texts, tr};
use view::prelude::*;

#[component]
pub fn RateLimitedConfirmModal(
    title: Str,
    retry_after: Option<f64>,
    on_retry: Option<Callback<()>>,
    describe: Option<Callback<Option<Str>, Str>>,
) -> Node {
    let duration = retry_after.map(format_rate_limit_duration);
    let description = match (describe, duration) {
        (Some(describe), duration) => describe.call(duration),
        (None, Some(duration)) => tr!(RATE_LIMITED_DURATION_BODY, duration = duration),
        (None, None) => tr!("Slow down and wait a moment before trying again."),
    };
    let secondary_text = on_retry
        .is_some()
        .then(|| if retry_after.is_some() { tr!(texts::TRY_AGAIN) } else { tr!(texts::CLOSE) });
    jsx! {
        <ConfirmModal title={title} description={description} secondaryText={secondary_text} onSecondary={on_retry}
            data-flx="app.rate-limited-confirm-modal.confirm-modal" />
    }
}
