// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessages.tsx: readFromState and checkPermissions

use base::{Id, Permissions};
use state::messaging::channel_messages::ChannelMessages;
use state::{guild_verification, message_edit, messaging_messages, permission, read_states, user_settings, Channel};
use std::rc::Rc;
use ui_base::accessibility::accessibility;

/// What the column reads of the stores; it is drawn anew when something of this changed.
#[derive(Clone)]
pub struct Snapshot {
    pub unread_count: u32,
    pub oldest_unread_message_id: Option<Id>,
    pub visual_unread_message_id: Option<Id>,
    pub ack_message_id: Option<Id>,
    pub messages: Rc<ChannelMessages>,
    pub message_group_spacing: f64,
    pub message_display_compact: bool,
    pub editing_message_id: Option<Id>,
    pub is_estimated: bool,
    pub acked_manually: bool,
}

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        let rest = |of: &Self| {
            let unread = (of.unread_count, of.oldest_unread_message_id, of.visual_unread_message_id, of.ack_message_id);
            let shown = (of.message_group_spacing, of.message_display_compact, of.editing_message_id);
            (unread, shown, of.is_estimated, of.acked_manually)
        };
        Rc::ptr_eq(&self.messages, &other.messages) && rest(self) == rest(other)
    }
}

impl Snapshot {
    pub fn read(channel_id: Id) -> Self {
        let reads = read_states();
        messaging_messages().version();
        reads.version();
        let compact = user_settings().get_message_display_compact();
        let read_state = reads.get_if_exists(channel_id);
        Self {
            unread_count: reads.get_unread_count(channel_id),
            oldest_unread_message_id: reads.get_oldest_unread_message_id(channel_id),
            visual_unread_message_id: reads.get_visual_unread_message_id(channel_id),
            ack_message_id: reads.ack_message_id(channel_id),
            messages: messaging_messages().get_messages(channel_id),
            message_group_spacing: accessibility().message_group_spacing_value(compact),
            message_display_compact: compact,
            editing_message_id: message_edit().get_editing_message_id(channel_id),
            is_estimated: read_state.as_ref().is_some_and(|state| state.estimated.get()),
            acked_manually: read_state.as_ref().is_some_and(|state| state.acked_manually.get()),
        }
    }
}

/// `canChat` and `canAttachFiles`
pub fn check_permissions(channel: &Rc<Channel>) -> (bool, bool) {
    if channel.is_private() {
        return (true, true);
    }
    let can_send_messages = permission().can(Permissions::SEND_MESSAGES, channel);
    let passes_verification = channel.guild_id.is_some_and(|guild| guild_verification().can_access_guild(guild));
    let can_chat = can_send_messages && passes_verification;
    (can_chat, can_chat && permission().can(Permissions::ATTACH_FILES, channel))
}
