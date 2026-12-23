// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/utils/ForumNotificationUtils.ts

use super::forum_channel_utils::get_post_forum;
use crate::{user_guild_settings, Channel};
use base::{tr, Id, Str};

pub fn resolve_new_post_notification_level(post: &Channel, message_id: Id) -> Option<i64> {
    let forum = get_post_forum(post).filter(|_| message_id == post.id)?;
    Some(user_guild_settings().resolve_effective_message_notifications(&forum))
}

pub fn format_new_post_notification_suffix(post: &Channel, message_id: Id) -> Option<Str> {
    let forum = get_post_forum(post).filter(|_| message_id == post.id)?;
    Some(tr!("New post in #{forumName}", forumName = forum.name.clone().unwrap_or_default()))
}
