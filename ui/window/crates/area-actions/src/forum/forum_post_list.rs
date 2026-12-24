// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/utils/ForumPostList.ts and hooks/useForumPosts.ts

use base::constants::thread_constants::{channel_flags, forum_sort_order_types, forum_tag_settings};
use base::Id;
use state::forum::forum_channel_utils::get_default_tag_setting;
use state::forum::forum_posts::{can_request_forum_posts, ForumListKind, ForumListState};
use state::read_state::read_state_commands;
use state::threads::channel_threads::last_activity_id;
use state::{channel_threads, channels, forum_posts, forum_read_state, read_states, slots, Channel};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::rc::Rc;
use view::prelude::*;

pub fn is_pinned_post(post: &Channel) -> bool {
    post.flags() & channel_flags::PINNED != 0
}

fn matches_tag_filter(applied: &[Id], asked: &[Id], setting: &str) -> bool {
    match setting {
        _ if asked.is_empty() => true,
        forum_tag_settings::MATCH_ALL => asked.iter().all(|tag| applied.contains(tag)),
        _ => asked.iter().any(|tag| applied.contains(tag)),
    }
}

pub struct ForumPostListView {
    pub searching: bool,
    /// The pinned post first.
    pub current: Vec<Rc<Channel>>,
    pub archived: Vec<Rc<Channel>>,
    pub list: ForumListState,
}

fn resolve_posts(forum_id: Id, ids: &[Id]) -> Vec<Rc<Channel>> {
    let known = ids.iter().filter_map(|id| channel_threads().get_thread(*id));
    known.filter(|post| post.parent_id == Some(forum_id)).collect()
}

/// Followed while drawing.
pub fn get_forum_post_list_view(forum: &Channel) -> ForumPostListView {
    let searching = forum_posts().is_searching(forum.id);
    if searching {
        let list = forum_posts().get_list(forum.id, ForumListKind::Search);
        return ForumPostListView { searching, current: resolve_posts(forum.id, &list.ids), archived: Vec::new(), list };
    }
    let list = forum_posts().get_list(forum.id, ForumListKind::Archived);
    let (sort_order, asked) = (forum_posts().get_sort_order(forum), forum_posts().get_tag_filter(forum.id));
    let setting = get_default_tag_setting(forum);
    let known = channel_threads().get_threads_for_parent(forum.id);
    let mut seen = HashSet::new();
    let (mut pinned, mut active, mut archived) = (None, Vec::new(), Vec::new());
    for post in known.into_iter().chain(resolve_posts(forum.id, &list.ids)) {
        if !seen.insert(post.id) || !matches_tag_filter(post.applied_tags(), &asked, setting) {
            continue;
        }
        if post.is_archived() {
            archived.push(post);
        } else if pinned.is_none() && is_pinned_post(&post) {
            pinned = Some(post);
        } else {
            active.push(post);
        }
    }
    let key = |post: &Rc<Channel>| {
        Reverse(if sort_order == forum_sort_order_types::CREATION_TIME { post.id } else { last_activity_id(post) })
    };
    active.sort_by_key(key);
    archived.sort_by_key(key);
    let current = pinned.into_iter().chain(active).collect();
    ForumPostListView { searching, current, archived, list }
}

pub fn use_post_data_prefetch(forum: &Rc<Channel>, post_ids: Vec<Id>) {
    let forum = forum.clone();
    use_effect((forum.clone(), post_ids.clone()), with!((forum) move || {
        if post_ids.is_empty() {
            return;
        }
        rx::untracked(|| {
            forum_posts().request_post_data(&forum, &post_ids);
            let Some(guild_id) = forum.guild_id.filter(|_| can_request_forum_posts(&forum)) else { return };
            if host::gateway::connection().is_connected() {
                forum_read_state().request_post_unreads(guild_id, forum.id, &post_ids);
            }
        });
    }));
}

/// A forum that is looked at counts as read; which posts were new when it was opened is remembered.
pub fn use_forum_viewing(forum_id: Id) {
    use_effect(forum_id, move || {
        forum_read_state().begin_viewing(forum_id);
        move || forum_read_state().end_viewing(forum_id)
    });
    let unread = read_states().has_unread(forum_id);
    let is_focused = slots::WINDOW_IS_FOCUSED.is_filled() && slots::WINDOW_IS_FOCUSED.call(());
    use_effect((forum_id, read_states().last_message_id(forum_id), unread, is_focused), move || {
        if is_focused && unread && rx::untracked(|| channels().get_channel(forum_id)).is_some() {
            read_state_commands::ack(forum_id, false, false);
        }
    });
}
