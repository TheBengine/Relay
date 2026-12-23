// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/components/ForumPostContextMenu.tsx

use super::forum_post_list::is_pinned_post;
use super::forum_post_tags_modal::ForumPostTagsModal;
use super::{can_edit_post_tags, report_forum_error};
use crate::threads::thread_menu_data;
use base::constants::thread_constants::channel_flags;
use base::tr;
use icons::{PushPinSimpleIcon, PushPinSimpleSlashIcon, TagIcon};
use state::forum::forum_channel_utils::get_post_forum;
use state::forum::forum_commands::set_post_pinned;
use state::messaging::message_commands::can_report_message;
use state::messaging::messaging_message::{Message, MessageOptions};
use state::slots::{self, ReportMessage};
use state::threads::thread_action_rules::{can_patch_thread, is_thread_moderator_for, ThreadPatch};
use state::{forum_posts, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::ReportMessageIcon;
use ui::action_menu::data_menu_renderer::{DataMenuRenderer, MenuData, MenuEntry};
use ui::commands::{context_menu_commands, modal_commands};
use ui::components::form::extract_error_message;
use ui::menu_group;
use view::prelude::*;

fn pin_entry(post: &Rc<Channel>, on_close: &Callback) -> Option<MenuEntry> {
    let is_pinned = is_pinned_post(post);
    let flags = post.flags() ^ channel_flags::PINNED;
    let is_allowed = is_thread_moderator_for(post)
        && !post.is_archived()
        && can_patch_thread(post, ThreadPatch { flags: Some(flags), ..Default::default() });
    let (post, on_close) = (post.clone(), on_close.clone());
    let toggle = move || {
        let post = post.clone();
        view::spawn(async move {
            if let Err(error) = set_post_pinned(&post, !is_pinned).await {
                report_forum_error(extract_error_message(&error));
            }
        });
        on_close.run();
    };
    is_allowed.then(|| {
        if is_pinned {
            MenuEntry::action(tr!("Unpin post"), toggle).icon(jsx! {
                <PushPinSimpleSlashIcon size={20} data-flx="forum.forum-post-context-menu.use-forum-post-menu-data.push-pin-simple-slash-icon" />
            })
        } else {
            MenuEntry::action(tr!("Pin post"), toggle).icon(jsx! {
                <PushPinSimpleIcon size={20} data-flx="forum.forum-post-context-menu.use-forum-post-menu-data.push-pin-simple-icon" />
            })
        }
    })
}

fn forum_post_menu_data(post: &Rc<Channel>, on_close: &Callback) -> MenuData {
    let mut groups = thread_menu_data(post, on_close);
    let Some(forum) = get_post_forum(post) else { return groups };
    let edit_tags = {
        let (id, on_close) = (post.id, on_close.clone());
        move || {
            modal_commands::push(move || jsx! { <ForumPostTagsModal postId={id} /> });
            on_close.run();
        }
    };
    let own = menu_group![
        pin_entry(post, on_close),
        (!forum.available_tags().is_empty() && can_edit_post_tags(post)).then(|| {
            MenuEntry::action(tr!("Edit tags"), edit_tags)
                .icon(jsx! { <TagIcon size={20} data-flx="forum.forum-post-context-menu.use-forum-post-menu-data.tag-icon" /> })
        }),
    ];
    let first = forum_posts().get_first_message(post.id).flatten();
    let options = MessageOptions { skip_reaction_hydration: true, ..Default::default() };
    let reportable = first.map(|first| Message::with_options(&first, options)).filter(can_report_message).map(Rc::new);
    if let Some(message) = reportable {
        let on_close = on_close.clone();
        let report = move || {
            on_close.run();
            slots::REPORT_MESSAGE.call(ReportMessage { message: message.clone(), on_finish: None });
        };
        let entry = MenuEntry::action(tr!("Report post"), report).danger().icon(jsx! { <ReportMessageIcon size={20} /> });
        // Before the last group.
        let before_last = if groups.is_empty() && own.is_empty() { 0 } else { groups.len().max(1) - 1 };
        groups.insert(before_last, menu_group![Some(entry)]);
    }
    if !own.is_empty() {
        groups.insert(0, own);
    }
    groups
}

#[component]
fn ForumPostContextMenu(post: Rc<Channel>, on_close: Callback) -> Node {
    jsx! { <DataMenuRenderer groups={forum_post_menu_data(&post, &on_close)} /> }
}

pub fn open_forum_post_context_menu(event: &MouseEvent, post: &Rc<Channel>) {
    let post = post.clone();
    let menu = move |on_close: Callback| jsx! { <ForumPostContextMenu post={&post} onClose={on_close} /> };
    context_menu_commands::open_from_event(event, menu, Default::default());
}
