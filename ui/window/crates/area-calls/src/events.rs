// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/events/{VoiceStateUpdate,VoiceServerUpdate,CallCreate,CallUpdate,CallDelete}.ts

use crate::state::pip::pip;
use crate::engine::connection::connection;
use crate::engine::gateway_voice_state::{handle_call_voice_states, handle_gateway_voice_state_update};
use crate::engine::media_engine::media_engine;
use crate::engine::voice_self_join_chime::play_self_join_chime_once;
use base::wire::{self, VoiceState};
use base::Str;
use host::timers::now;
use rx::untracked;
use ::state::live::{on_news, News};
use ::state::notification::sound_commands::{play_one_shot_sound_immediately_bypassing_self_deafened, play_sound_bypassing_self_deafened};
use ::state::notification::sound_utils::SoundType;
use ::state::{call_state, voice_states};
use std::cell::RefCell;

const JOIN_CHIME_DUPLICATE_WINDOW_MS: f64 = 2000.0;

thread_local! { static RECENT_JOIN_CHIMES: RefCell<Vec<(Str, f64)>> = const { RefCell::new(Vec::new()) }; }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Chime {
    Join,
    Leave,
}

fn chime(state: &VoiceState, id: &Str) -> Option<Chime> {
    let call = connection().state();
    let here = call.channel.filter(|_| call.connected)?;
    if voice_states().is_connection_ignored(id) {
        return None;
    }
    let before = voice_states().get_voice_state_by_connection_id(id).and_then(|state| state.channel_id.cloned());
    let after = state.channel_id.cloned();
    if after == Some(here) && before != after {
        Some(Chime::Join)
    } else if before == Some(here) && after != before {
        Some(Chime::Leave)
    } else {
        None
    }
}

fn handle_voice_state_update(state: &VoiceState) {
    let guild = state.guild_id.cloned();
    let id = state.connection_id.cloned();
    let chime = id.as_ref().and_then(|id| untracked(|| chime(state, id)));
    handle_gateway_voice_state_update(guild, state);
    let (Some(chime), Some(id)) = (chime, id) else { return };
    let now = now();
    let recent = RECENT_JOIN_CHIMES.with_borrow_mut(|recent| {
        recent.retain(|(_, at)| now - at < JOIN_CHIME_DUPLICATE_WINDOW_MS);
        recent.iter().any(|(known, _)| *known == id)
    });
    match chime {
        Chime::Join if recent => {}
        Chime::Join => {
            RECENT_JOIN_CHIMES.with_borrow_mut(|recent| recent.push((id.clone(), now)));
            if untracked(|| connection().connection_id()).as_ref() == Some(&id) {
                play_self_join_chime_once(Some(&id));
            } else {
                play_one_shot_sound_immediately_bypassing_self_deafened(SoundType::UserJoin, false);
            }
        }
        Chime::Leave => {
            RECENT_JOIN_CHIMES.with_borrow_mut(|recent| recent.retain(|(known, _)| *known != id));
            play_sound_bypassing_self_deafened(SoundType::UserLeave, false);
        }
    }
}

fn handle_call(call: &wire::Call) {
    call_state().handle_call(call);
    if let Some(states) = call.voice_states.value() {
        handle_call_voice_states(call.channel_id, states);
    }
}

fn hear(news: &News) {
    match news {
        News::Ready(ready) => {
            voice_states().handle_gateway_ready(&ready.guilds);
            call_state().handle_gateway_ready();
        }
        News::GuildCreated(guild) => voice_states().handle_guild_create(guild),
        News::GuildGone { guild_id, .. } => media_engine().handle_guild_delete(*guild_id),
        News::ChannelGone(channel) => {
            media_engine().handle_channel_delete(*channel);
            call_state().handle_call_delete(*channel);
            pip().clear_for_channel(*channel);
        }
        News::VoiceState(state) => handle_voice_state_update(state),
        News::PassiveVoice(updates) => {
            for state in updates.voice_states.value().into_iter().flatten() {
                voice_states().handle_gateway_voice_state_update(Some(updates.guild_id), state);
            }
        }
        News::VoiceServer(server) => media_engine().handle_voice_server_update(server),
        News::VoiceJoinQueued(queued) => media_engine().handle_voice_join_queued(queued.guild_id, queued.channel_id, queued.retry_after_ms),
        News::CallCreated(call) => {
            ui_base::state::dimension().forget_channel(call.channel_id);
            handle_call(call);
        }
        News::CallChanged(call) => handle_call(call),
        News::CallEnded(channel) => call_state().handle_call_delete(*channel),
        News::CallParticipants { channel_id, participants } => call_state().handle_call_participants(*channel_id, participants),
        News::GatewayError { code, .. } => media_engine().handle_gateway_error(code),
        News::FatalCrash => {
            media_engine().disconnect_from_voice_channel(crate::engine::connection::DisconnectReason::User);
        }
        _ => {}
    }
}

pub fn start() {
    on_news(hear);
}
