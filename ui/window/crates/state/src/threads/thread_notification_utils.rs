// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/utils/ThreadNotificationUtils.ts

use crate::{channels, thread_memberships, user_guild_settings, Channel};
use base::constants::notification_constants::message_notifications;
use base::constants::thread_constants::thread_member_flags;
use base::Id;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadNotificationSetting {
    #[default]
    Default,
    AllMessages,
    OnlyMentions,
    NoMessages,
}

pub fn get_thread_parent(thread: &Channel) -> Option<Rc<Channel>> {
    channels().get_channel(thread.parent_id?)
}

fn is_thread_parent_muted(thread: &Channel) -> bool {
    thread.parent_id.is_some_and(|parent| user_guild_settings().is_muted_at_any_level(thread.guild_id, parent))
}

pub fn is_thread_muted_in_sidebar(thread: &Channel) -> bool {
    thread_memberships().is_muted(thread.id)
        || thread.parent_id.is_some_and(|parent| user_guild_settings().is_channel_directly_muted(thread.guild_id, parent))
}

pub fn is_thread_muted(thread: &Channel) -> bool {
    thread_memberships().is_muted(thread.id) || is_thread_parent_muted(thread)
}

pub fn get_thread_notification_setting(thread_id: Id) -> ThreadNotificationSetting {
    let flags = thread_memberships().get(thread_id).map_or(0, |membership| membership.flags);
    if flags & thread_member_flags::ALL_MESSAGES != 0 {
        ThreadNotificationSetting::AllMessages
    } else if flags & thread_member_flags::ONLY_MENTIONS != 0 {
        ThreadNotificationSetting::OnlyMentions
    } else if flags & thread_member_flags::NO_MESSAGES != 0 {
        ThreadNotificationSetting::NoMessages
    } else {
        ThreadNotificationSetting::Default
    }
}

pub fn get_thread_notification_flag(setting: ThreadNotificationSetting) -> u32 {
    match setting {
        ThreadNotificationSetting::AllMessages => thread_member_flags::ALL_MESSAGES,
        ThreadNotificationSetting::OnlyMentions => thread_member_flags::ONLY_MENTIONS,
        ThreadNotificationSetting::NoMessages => thread_member_flags::NO_MESSAGES,
        ThreadNotificationSetting::Default => 0,
    }
}

pub fn resolve_thread_notification_level(thread: &Channel) -> i64 {
    match get_thread_notification_setting(thread.id) {
        ThreadNotificationSetting::AllMessages => message_notifications::ALL_MESSAGES,
        ThreadNotificationSetting::OnlyMentions => message_notifications::ONLY_MENTIONS,
        ThreadNotificationSetting::NoMessages => message_notifications::NO_MESSAGES,
        ThreadNotificationSetting::Default => get_thread_parent(thread)
            .map_or(message_notifications::ONLY_MENTIONS, |parent| user_guild_settings().resolve_effective_message_notifications(&parent)),
    }
}
