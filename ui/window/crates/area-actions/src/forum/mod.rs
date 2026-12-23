// SPDX-License-Identifier: AGPL-3.0-or-later

//! Forums: the list of posts, the field for a new one, and what stands around a post. A post is a thread and is
//! opened, closed and named as one (`crate::threads`).

mod forum_channel_view;
mod forum_media;
mod forum_post_actions;
mod forum_post_card;
mod forum_post_composer;
mod forum_post_context_menu;
mod forum_post_drafts;
mod forum_post_list;
mod forum_post_tags_modal;
mod forum_tag_picker;
mod forum_tag_pill;
mod forum_toolbar;

use base::wire::{Field, ReactionEmoji};
use base::{tr, Str};
use icons::{ArrowLineUpIcon, Weight};
use shared::messaging::message_navigator::{go_to_message, MessageJumpOptions};
use shared::ChannelHeaderIcon;
use state::emoji::emoji_types::FlatEmoji;
use state::expressions::skin_tone_utils::get_skin_toned_surrogate;
use state::threads::thread_action_rules::{
    can_create_thread_in, can_patch_thread, can_set_tags, get_thread_actor_context, is_moderator_of_parent, ThreadCreateKind,
    ThreadPatch,
};
use state::{slots, thread_guilds, Channel};
use std::rc::Rc;
use ui::commands::toast_commands;
use view::prelude::*;

pub(crate) fn register() {
    forum_post_drafts::start();
    slots::FORUM_CHANNEL.fill(|forum| jsx! { <forum_channel_view::ForumChannelView key={forum.id.to_string()} forum={&forum} /> });
    slots::JUMP_TO_ORIGINAL_POST_BUTTON.fill(|post| jsx! { <JumpToOriginalPostButton post={post} /> });
    slots::FORUM_POST_ACTIONS.fill(|post| jsx! { <forum_post_actions::ForumPostActions post={post} /> });
}

#[component]
fn JumpToOriginalPostButton(post: Rc<Channel>) -> Node {
    jsx! {
        <ChannelHeaderIcon
            icon={ArrowLineUpIcon::ICON}
            iconWeight={Weight::Bold}
            label={tr!("Jump to the original post")}
            onClick={move || go_to_message(post.id, post.id, MessageJumpOptions::default())}
            data-flx="forum.jump-to-original-post-button.channel-header-icon.jump-to-original-post"
        />
    }
}

fn can_create_post(forum: &Channel) -> bool {
    thread_guilds().is_active(forum.guild_id) && forum.is_thread_only() && can_create_thread_in(forum, ThreadCreateKind::ForumPost)
}

fn can_use_tag(forum: &Channel, is_moderated: bool) -> bool {
    !is_moderated || is_moderator_of_parent(forum)
}

fn can_edit_post_tags(post: &Channel) -> bool {
    let is_allowed = can_patch_thread(post, ThreadPatch { applied_tags: true, ..Default::default() });
    is_allowed && get_thread_actor_context(post).is_some_and(|ctx| can_set_tags(ctx, false).is_ok())
}

fn report_forum_error(detail: Str) {
    toast_commands::error(tr!("Couldn't update the post: {detail}", detail = detail));
}

/// `toReactionEmoji`
fn to_reaction_emoji(emoji: &FlatEmoji) -> ReactionEmoji {
    match emoji.id {
        Some(id) => ReactionEmoji { id: Field::Is(id), name: emoji.unique_name.clone(), animated: Field::Is(emoji.animated), ..Default::default() },
        None => ReactionEmoji { name: get_skin_toned_surrogate(emoji).into(), ..Default::default() },
    }
}
