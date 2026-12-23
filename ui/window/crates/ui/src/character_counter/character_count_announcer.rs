// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/character_counter/CharacterCountAnnouncer.tsx

use base::tr;
use css::CharacterCountAnnouncer as styles;
use view::prelude::*;

const NEARING_LIMIT_THRESHOLD: i64 = 50;
const ANNOUNCE_DEBOUNCE_MS: i32 = 400;

fn use_debounced_value<T: Clone + PartialEq + 'static>(value: T, delay_ms: i32) -> T {
    let debounced = use_state(|| value.clone());
    use_effect((value.clone(), delay_ms), move || Timer::after(delay_ms, move || debounced.set(value)));
    debounced.get()
}

/// Says to those who hear the page how many characters are left.
#[component]
pub fn CharacterCountAnnouncer(current_length: i64, max_length: i64) -> Node {
    let remaining = max_length - use_debounced_value(current_length, ANNOUNCE_DEBOUNCE_MS);
    let has_limit = max_length > 0;
    let is_nearing_limit = (0..=NEARING_LIMIT_THRESHOLD).contains(&remaining);
    let polite = (has_limit && is_nearing_limit)
        .then(|| tr!("{remaining, plural, one {# character left} other {# characters left}}", remaining));
    let assertive =
        (has_limit && remaining < 0).then(|| tr!("Character limit exceeded by {remaining}", remaining = -remaining));
    jsx! { <>
        <span className={styles::srOnly} role="status" aria-live="polite" data-flx="ui.character-counter.character-count-announcer.polite">
            {polite}
        </span>
        <span className={styles::srOnly} role="alert" aria-live="assertive" data-flx="ui.character-counter.character-count-announcer.assertive">
            {assertive}
        </span>
    </> }
}
