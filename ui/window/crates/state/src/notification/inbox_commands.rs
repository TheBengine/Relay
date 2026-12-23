// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/inbox/commands/InboxCommands.tsx

//! With `getMarkableUnreadChannels` of UnreadChannelsContent.tsx.

use super::inbox::InboxTab;
use crate::component_bus::INBOX_OPEN;
use crate::messaging::channel_textarea_focus_utils;
use crate::messaging::tasks::spawn;
use crate::read_state::read_state_commands::bulk_ack_channels;
use crate::slots::{self, Confirm, ConfirmWithCheckbox};
use crate::{channels, guild_mature_content_agree, inbox, read_states, user_guild_settings, Channel};
use base::{tr, Id};
use rx::untracked;
use std::rc::Rc;

const INBOX: &str = "inbox";

/// Channels with something new, the newest first.
pub fn get_markable_unread_channels() -> Vec<Rc<Channel>> {
    let is_markable = |channel: &Rc<Channel>| {
        let has_unread = read_states().has_unread(channel.id);
        let has_mentions = read_states().get_mention_count(channel.id) > 0;
        (has_unread || has_mentions)
            && user_guild_settings().should_show_channel_in_unread_inbox(channel, has_unread, has_mentions)
            && !guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id)
    };
    let last = |channel: &Channel| {
        let message = read_states().last_message_id(channel.id).or(channel.last_message_id);
        message.map_or_else(|| channel.created_at(), Id::timestamp)
    };
    let ids = read_states().get_channel_ids();
    let found = ids.into_iter().filter_map(|id| channels().get_channel(id)).filter(is_markable);
    let mut found: Vec<(f64, Rc<Channel>)> = found.map(|channel| (last(&channel), channel)).collect();
    found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    found.into_iter().map(|(_, channel)| channel).collect()
}

pub fn set_tab(tab: InboxTab) {
    inbox().set_tab(tab);
}

pub fn close_inbox_and_focus_message(channel_id: Id, message_id: Id) {
    slots::CLOSE_POPOUT.call(INBOX);
    channel_textarea_focus_utils::focus_message_after_jump(channel_id, message_id);
}

/// Shows where the first bookmark went, once.
pub fn reveal_bookmarks_popout_for_first_save() -> bool {
    if !untracked(|| inbox().should_auto_open_bookmarks_popout_for_first_save()) {
        return false;
    }
    let is_inbox_open = untracked(|| slots::POPOUT_IS_OPEN.call(INBOX));
    if !is_inbox_open && !INBOX_OPEN.has_subscribers() {
        return false;
    }
    inbox().set_tab(InboxTab::Bookmarks);
    if !is_inbox_open {
        INBOX_OPEN.dispatch(());
    }
    inbox().mark_bookmarks_popout_auto_opened_for_first_save();
    true
}

pub fn mark_all_inbox_channels_as_read() {
    let channel_ids: Rc<[Id]> = untracked(|| get_markable_unread_channels().iter().map(|channel| channel.id).collect());
    if channel_ids.is_empty() {
        return;
    }
    let mark = move || {
        let channel_ids = channel_ids.clone();
        spawn(async move { bulk_ack_channels(&channel_ids).await });
    };
    if untracked(|| inbox().skip_mark_all_as_read_confirmation()) {
        return mark();
    }
    slots::CONFIRM_WITH_CHECKBOX.call(ConfirmWithCheckbox {
        confirm: Confirm {
            title: tr!("Mark inbox as read?"),
            description: tr!("Mark every unread channel as read."),
            primary_text: tr!("Mark as read"),
            primary_variant: "primary",
            on_primary: Rc::new(|| {}),
        },
        checkbox: tr!("Don't ask me again"),
        on_primary: Rc::new(move |checkbox_checked| {
            if checkbox_checked {
                inbox().set_skip_mark_all_as_read_confirmation(true);
            }
            mark();
        }),
    });
}
