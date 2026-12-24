// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/utils/ForumChannelUtils.ts

use crate::channel::channel::Channel;
use crate::{channel_threads, channels};
use base::constants::channel_constants::channel_types;
use base::constants::thread_constants::{channel_flags, forum_layout_types, forum_sort_order_types, forum_tag_settings};
use base::{wire, Id};
use std::rc::Rc;

pub fn is_media_channel(forum: &Channel) -> bool {
    forum.kind == channel_types::GUILD_MEDIA
}

pub fn get_default_sort_order(forum: &Channel) -> u32 {
    match forum.thread_fields.default_sort_order {
        Some(forum_sort_order_types::CREATION_TIME) => forum_sort_order_types::CREATION_TIME,
        _ => forum_sort_order_types::LATEST_ACTIVITY,
    }
}

pub fn get_default_layout(forum: &Channel) -> u32 {
    if is_media_channel(forum) || forum.thread_fields.default_forum_layout == Some(forum_layout_types::GRID) {
        return forum_layout_types::GRID;
    }
    forum_layout_types::LIST
}

pub fn get_default_tag_setting(forum: &Channel) -> &'static str {
    match forum.thread_fields.default_tag_setting.as_deref() {
        Some(forum_tag_settings::MATCH_ALL) => forum_tag_settings::MATCH_ALL,
        _ => forum_tag_settings::MATCH_SOME,
    }
}

pub fn get_default_reaction(forum: &Channel) -> Option<&wire::DefaultReactionEmoji> {
    let reaction = forum.thread_fields.default_reaction_emoji.as_ref();
    reaction.filter(|reaction| reaction.emoji_id.value().is_some() || reaction.emoji_name.value().is_some())
}

pub fn is_tag_required(forum: &Channel) -> bool {
    forum.flags() & channel_flags::REQUIRE_TAG != 0
}

pub fn hides_media_downloads(forum: &Channel) -> bool {
    is_media_channel(forum) && forum.flags() & channel_flags::HIDE_MEDIA_DOWNLOAD_OPTIONS != 0
}

pub fn get_forum_tags(forum: &Channel, tag_ids: &[Id]) -> Vec<wire::ForumTag> {
    tag_ids.iter().filter_map(|id| forum.available_tags().iter().rfind(|tag| tag.id == *id).cloned()).collect()
}

/// The forum a post stands in; nothing for an ordinary thread.
pub fn get_post_forum(post: &Channel) -> Option<Rc<Channel>> {
    let parent_id = post.parent_id.filter(|_| post.is_thread())?;
    channels().get_channel(parent_id).filter(|parent| parent.is_thread_only())
}

pub fn is_original_poster(channel_id: Id, author_id: Id) -> bool {
    channel_threads()
        .get_thread(channel_id)
        .is_some_and(|post| get_post_forum(&post).is_some() && post.owner_id == Some(author_id))
}
