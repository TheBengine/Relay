// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageCharacterCounter.tsx

use css::MessageCharacterCounter as styles;
use ui::character_counter::CharacterCounter;
use view::prelude::*;

/// Shown from four fifths of `max_length` on.
#[component]
pub fn MessageCharacterCounter(current_length: i64, max_length: i64) -> Node {
    if current_length as f64 <= max_length as f64 * 0.8 {
        return Node::Empty;
    }
    jsx! {
        <div className={styles::container} data-flx="channel.message-character-counter.container">
            <CharacterCounter currentLength={current_length} maxLength={max_length} />
        </div>
    }
}
