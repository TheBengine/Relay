// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::app::resettable_states::register;
use crate::messaging::{embeddable_code_link_content, favorites, last_visit, messaging_messages, textual_preview};
use crate::{message_poll_votes, message_reactions, message_references, saved_messages};

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    embeddable_code_link_content::start();
    favorites::start();
    messaging_messages::start();
    last_visit::start();
    textual_preview::start();
    register("MessagePollVotes", || message_poll_votes().handle_gateway_ready());
    register("MessageReactions", || message_reactions().handle_gateway_ready());
    register("MessageReferences", || message_references().reset());
    register("SavedMessages", || saved_messages().handle_account_reset());
}
