// SPDX-License-Identifier: AGPL-3.0-or-later

//! The row of reactions below a message, who reacted, and who voted in a poll.

mod counted_set_users_page;
pub(crate) mod message_reactions;
mod message_reactions_content;
mod message_reactions_modal;
mod poll_voters_modal;
mod reaction_tooltip;
pub mod reaction_utils;

use state::slots::{self, MessageReactionsShown};
use ui::commands::modal_commands;
use view::prelude::*;

pub(crate) fn register() {
    slots::MESSAGE_REACTIONS.fill(|MessageReactionsShown { message, is_preview, on_popout_toggle }| jsx! {
        <message_reactions::MessageReactions message={message} isPreview={is_preview} onPopoutToggle={on_popout_toggle} />
    });
    slots::OPEN_MESSAGE_REACTIONS.fill(|message| {
        let Some(first) = message.reactions().first().cloned() else { return };
        modal_commands::push(move || jsx! {
            <message_reactions_modal::MessageReactionsModal channelId={message.channel_id} messageId={message.id} openToReaction={first.clone()} />
        });
    });
    slots::OPEN_POLL_VOTERS.fill(|(message, answer)| {
        modal_commands::push(move || jsx! { <poll_voters_modal::PollVotersModal message={message.clone()} openToAnswerId={answer} /> });
    });
}
