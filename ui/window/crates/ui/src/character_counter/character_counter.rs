// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/character_counter/CharacterCounter.tsx, without the offer of a longer limit.

use super::CharacterCountAnnouncer;
use crate::Tooltip;
use base::numbers::number;
use base::tr;
use css::CharacterCounter as styles;
use view::prelude::*;

#[component]
pub fn CharacterCounter(current_length: i64, max_length: i64, class_name: Option<Str>) -> Node {
    let remaining = max_length - current_length;
    let tooltip = if remaining < 0 {
        tr!("Message is too long")
    } else {
        tr!("{remaining, plural, one {# character left} other {# characters left}}", remaining)
    };
    let color = if remaining < 50 { styles::textDanger } else { styles::textTertiary };
    jsx! { <>
        <Tooltip text={tooltip} data-flx="ui.character-counter.character-counter.tooltip--2">
            <span
                aria-hidden="true"
                data-flx="ui.character-counter.character-counter.counter-span"
                className={cx![styles::counterSpan, color, class_name]}
            >
                {number(remaining as f64)}
            </span>
        </Tooltip>
        <CharacterCountAnnouncer currentLength={current_length} maxLength={max_length} />
    </> }
}
