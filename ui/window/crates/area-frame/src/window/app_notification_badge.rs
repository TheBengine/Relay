// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/AppNotificationBadge.ts and AppBadgeCount.ts

// Relay's window has no icon in a browser's tab and is not installed as a page, so only its title counts.

use super::document_title::set_document_title_badge;
use base::constants::user_constants::relationship_types;
use state::{guild_read_state, notification, relationships, runtime_config};
use view::prelude::*;

/// "(3) Relay": mentions, unread direct messages and requests of friends; "• Relay" with anything unread.
#[component]
pub fn AppBadge() -> Node {
    let config = runtime_config();
    let mentions = guild_read_state().mention_count_across_guilds(config.direct_messages_disabled());
    let requests = if config.friends_disabled() {
        0
    } else {
        let known = relationships().get_relationships();
        known.iter().filter(|relationship| relationship.kind == relationship_types::INCOMING_REQUEST).count()
    };
    let total = mentions + u32::try_from(requests).unwrap_or(u32::MAX);
    let show_unread = guild_read_state().any_guild_unread() && notification().unread_message_badge_enabled();
    use_effect((total, show_unread), move || set_document_title_badge(total, show_unread));
    use_effect((), || || set_document_title_badge(0, false));
    Node::Empty
}
