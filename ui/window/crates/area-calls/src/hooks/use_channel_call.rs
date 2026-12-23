// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/GuildChannelView.tsx (its call) and
// voice/hooks/useCompactCallExpansionState.ts

use super::use_pending_voice_connection::use_pending_voice_connection;
use crate::components::call_view::fullscreen::use_voice_call_fullscreen_view_state;
use crate::engine::connection::{connection, Place};
use crate::state::compact_voice_call_height::{compact_voice_call_height, get_guild_voice_call_expansion_key};
use std::rc::Rc;
use ::state::slots::{ChannelCall, ChannelCallCommands};
use ::state::Channel;
use view::prelude::*;

pub fn use_channel_call(channel: &Rc<Channel>) -> ChannelCall {
    let id = channel.id;
    let is_voice = channel.is_voice_like();
    let call = connection().state();
    let connected = is_voice && call.connected && call.place() == Some(Place { guild: channel.guild_id, channel: id });
    let fullscreen = use_voice_call_fullscreen_view_state(connected, format!("guild-voice:{id}").into());
    let pending = use_pending_voice_connection(channel.guild_id, is_voice.then_some(id), || {});
    let key = get_guild_voice_call_expansion_key(id);
    let expanded = compact_voice_call_height().get_expanded_for_key(&key, true);
    let joining = pending.is_pending;
    ChannelCall {
        connected,
        popped_out: false,
        fullscreen: fullscreen.request,
        joining,
        expanded,
        commands: is_voice.then(|| ChannelCallCommands {
            join: Callback::new(move |()| pending.start_connection(true, Vec::new())),
            open_fullscreen: fullscreen.open,
            close_fullscreen: fullscreen.close,
            set_expanded: Callback::new(move |expanded: bool| compact_voice_call_height().set_expanded_for_key(&key, expanded, true)),
        }),
    }
}
