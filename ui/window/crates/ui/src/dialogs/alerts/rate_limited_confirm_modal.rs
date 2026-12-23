// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/alerts/RateLimitedConfirmModal.tsx

use crate::dialogs::ConfirmModal;
use crate::utils::rate_limit_duration::format_rate_limit_duration;
use base::{texts, tr};
use view::prelude::*;

#[component]
pub fn RateLimitedConfirmModal(
    title: Str,
    /// Seconds.
    retry_after: Option<f64>,
    on_retry: Option<Callback>,
    /// The text in place of the usual one, from how long to wait.
    describe: Option<Callback<Option<Str>, Str>>,
) -> Node {
    let duration = retry_after.map(format_rate_limit_duration);
    let description = match (describe, duration) {
        (Some(describe), duration) => describe.call(duration),
        (None, Some(duration)) => tr!("You're being rate limited. Wait {duration} before trying again.", duration = &*duration),
        (None, None) => tr!("Slow down and wait a moment before trying again."),
    };
    let Some(on_retry) = on_retry else { return jsx! { <ConfirmModal title={title} description={description} /> } };
    jsx! {
        <ConfirmModal title={title} description={description} onSecondary={move |_: bool| on_retry.run()}
            secondaryText={if retry_after.is_some() { texts::TRY_AGAIN } else { texts::CLOSE }} />
    }
}
