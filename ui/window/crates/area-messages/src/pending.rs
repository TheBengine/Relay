// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stands in for stores and commands of `state` until they are there; each is swapped here, in one place.

use base::{Id, Str};
use markdown::text::plaintext::{render_ast_to_plaintext, PlaintextOptions};
use state::messaging::message_commands::{jump_to_message, JumpToMessageOptions};
use state::User;
use std::rc::Rc;

// ---- moderation/state/LocalUserSpamOverride.ts ----

/// `LocalUserSpamOverride.isUserMarkedAsSpammer`, without this person's own marks.
pub fn is_user_marked_as_spammer(user: &User) -> bool {
    const SPAMMER: u64 = base::constants::user_constants::public_user_flags::SPAMMER as u64;
    user.flags as u64 & SPAMMER == SPAMMER
}
/// `LocalUserSpamOverride.version`
pub fn spam_override_version() -> u32 {
    0
}

// ---- messaging/utils/MessageNavigator.ts and MessageCopyTextUtils.ts; the list's worker brings both into `shared` ----

/// Shows a message of this channel; `back` is the message the way back leads to.
pub fn go_to_message(channel_id: Id, message_id: Id, back: (Id, Id)) {
    let (return_channel_id, return_to_message_id) = back;
    if rx::untracked(|| state::navigation().channel_id()) == Some(channel_id) {
        jump_to_message(JumpToMessageOptions {
            channel_id,
            message_id,
            return_to_message_id: Some(return_to_message_id),
            return_channel_id: Some(return_channel_id),
            ..Default::default()
        });
        return;
    }
    let guild = rx::untracked(|| state::channels().get_channel(channel_id)).and_then(|channel| channel.guild_id);
    state::navigation::navigation_commands::navigate_to_message(guild, channel_id, message_id, Default::default());
}

/// `buildMessageContentCopyText`
pub fn build_message_content_copy_text(
    nodes: &[markdown_ast::Node],
    channel_id: Id,
    mention_channels: Rc<[base::wire::ChannelMention]>,
) -> Str {
    let options = PlaintextOptions {
        channel_id: Some(channel_id),
        include_emoji_names: true,
        include_link_urls: true,
        mention_channels: Some(mention_channels),
        ..Default::default()
    };
    let text = render_ast_to_plaintext(nodes, &options).replace("\r\n", "\n").replace('\u{a0}', " ");
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for line in &mut lines[..last] {
        *line = line.trim_end_matches([' ', '\t']);
    }
    let mut joined = lines.join("\n");
    while joined.contains("\n\n\n") {
        joined = joined.replace("\n\n\n", "\n\n");
    }
    joined.trim().to_owned().into()
}
