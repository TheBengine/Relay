// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/QuickReactionStore.ts

use state::emoji::emoji_types::FlatEmoji;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

/// The emojis used most. They stay as they are while a bar or menu is there, also when one is used now.
pub fn use_quick_reaction_emojis(channel: Option<&Rc<Channel>>, count: usize, enabled: bool) -> Rc<[Rc<FlatEmoji>]> {
    let is_active = enabled && count > 0;
    use_memo((is_active, channel.map(|channel| channel.id), count), || {
        if !is_active {
            return Rc::from([]);
        }
        untracked(|| state::emoji().get_quick_reaction_emojis(channel.map(|channel| &**channel), count).into())
    })
}
