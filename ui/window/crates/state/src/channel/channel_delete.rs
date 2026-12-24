// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/events/ChannelDelete.ts

#[allow(unused_imports)]
use crate::*;
use base::wire;

/// Everything here forgets the channel.
pub fn cleanup_channel_local_state(channel: &wire::Channel) {
    if slots::CHANNEL_GONE.is_filled() {
        slots::CHANNEL_GONE.call(channel.id);
    }
    slowmode().delete_channel(channel.id);
    messaging_drafts().delete_channel_draft(channel.id);
    saved_messages().handle_channel_delete(channel);
    channel_pins().handle_channel_delete(channel);
    channels().handle_channel_delete(channel);
    permission().handle_channel_delete(channel.id, channel.guild_id.cloned());
    guild_read_state().handle_channel_delete(channel.id);
    voice::voice_session_restore::voice_session_restore().clear_snapshot_for_channel(channel.id);
    invites().handle_channel_delete(channel.id);
    read_states().handle_channel_delete(channel);
    selected_channel().handle_channel_delete(channel);
    mention_feed().handle_channel_delete(channel);
}
