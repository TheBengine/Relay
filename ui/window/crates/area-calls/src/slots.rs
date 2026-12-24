// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the other areas see of the call.

use crate::hooks::user_voice_activities::{use_stream_watch, use_voice_join, user_voice_activities};
use crate::menus::{copy_voice_diagnostics, voice_participant_menu_item};
use crate::commands::{call_commands, call_utils, join_voice, voice_state_commands};
use crate::components::call_view::compact_call_view::channel_compact_call_surface;
use crate::components::call_view::stream_header_info::CompactVoiceCallStreamHeaderInfo;
use crate::components::call_buttons::{is_between_strangers, VideoCallButton, VoiceCallButton};
use crate::components::call_view::voice_call_view;
use crate::components::direct_call::use_direct_call;
use crate::components::incoming_call::IncomingCallManager;
use crate::components::pip_overlay::PiPOverlay;
use crate::components::voice_reconnection_manager::VoiceReconnectionManager;
use crate::components::voice_e2ee_indicator::{is_channel_call_encrypted, VoiceE2EEIndicator};
use crate::components::voice_settings_menus::voice_audio_settings_menu;
use crate::components::voice_connection_status::VoiceConnectionStatus;
use crate::engine::connection::{connection, DisconnectReason};
use crate::engine::local_audio::{apply_push_to_mute_hold, apply_push_to_talk_hold, effective_audio, mute_reason, reconcile_local_audio_state};
use crate::engine::media_engine::{media_engine, ConnectOptions};
use crate::engine::own_media::set_camera_enabled;
use crate::hooks::use_call_header_state::{call_header_state, ControlsVariant};
use crate::hooks::use_channel_call::use_channel_call;
use crate::participants_list::{CollapsedCategoryVoiceParticipants, CollapsedChannelAvatarStack, VoiceParticipantsList};
use crate::state::compact_voice_call_height::{compact_voice_call_height, get_compact_voice_call_expansion_key, get_guild_voice_call_expansion_key};
use crate::state::presented_incoming_call::presented_incoming_call;
use crate::state::voice_call_fullscreen::voice_call_fullscreen;
use rx::untracked;
use ::state::slots::*;
use view::prelude::*;
use base::Id;
use ::state::{call_state, channels, local_voice_state, voice_states};

fn own_audio() -> OwnAudio {
    let state = connection().connection_id().and_then(|id| voice_states().get_voice_state_by_connection_id(&id));
    let reason = mute_reason();
    let audio = effective_audio();
    OwnAudio {
        muted: audio.mute,
        deafened: audio.deaf,
        guild_muted: state.as_ref().is_some_and(|state| state.mute.or(false)),
        guild_deafened: state.as_ref().is_some_and(|state| state.deaf.or(false)),
        permission_muted: reason == Some(MuteReason::Permission),
        mute_reason: reason,
    }
}

fn voice_command(command: VoiceCommand) {
    match command {
        VoiceCommand::PushToTalk(held) => apply_push_to_talk_hold(held),
        VoiceCommand::PushToMute(held) => apply_push_to_mute_hold(held),
        VoiceCommand::PushToTalkModeChanged => reconcile_local_audio_state(),
        VoiceCommand::ToggleCamera => {
            let enabled = !untracked(|| local_voice_state().get_self_video());
            view::spawn(async move {
                if let Err(error) = set_camera_enabled(enabled, None, true).await {
                    ui::commands::toast_commands::error(error.message);
                }
            });
        }
        VoiceCommand::Connect { guild, channel } => media_engine().connect_to_voice_channel(guild, channel, ConnectOptions::default()),
        VoiceCommand::Disconnect => media_engine().disconnect_from_voice_channel(DisconnectReason::User),
        VoiceCommand::StartCall { channel, .. }
            if untracked(|| channels().get_channel(channel).is_some_and(|channel| is_between_strangers(&channel))) => {}
        VoiceCommand::StartCall { channel, silent } => call_utils::request_start_call(channel, silent, call_utils::CallKind::Voice),
        VoiceCommand::AcceptCall(channel) => call_commands::join_call(channel),
        VoiceCommand::DeclineCall(channel) => call_commands::reject_call(channel),
    }
}

/// The call that goes on here without this person.
fn joinable_call(channel: Id) -> Option<Callback<()>> {
    let channel = channels().get_channel(channel).filter(|channel| channel.is_private())?;
    (call_header_state(&channel).controls == ControlsVariant::Join).then(|| Callback::new(move |()| call_commands::join_call(channel.id)))
}

/// Does the call stand in place of the chat and its text field?
fn call_hides_textarea(id: Id) -> bool {
    let Some(channel) = channels().get_channel(id) else { return false };
    if channel.is_voice_like() {
        return compact_voice_call_height().get_expanded_for_key(&get_guild_voice_call_expansion_key(id), true);
    }
    let own = connection().state();
    if !channel.is_private() || !own.connected || own.channel != Some(id) {
        return false;
    }
    call_state().get_call(id).is_some_and(|call| {
        compact_voice_call_height().get_expanded_for_key(&get_compact_voice_call_expansion_key(id, call.message_id), false)
    })
}

pub fn fill() {
    START_CALL_NOTICES.fill(|()| crate::relay::call_state::relay_call_state().start());
    VOICE_CONNECTION_STATUS.fill(|()| jsx! { <VoiceConnectionStatus /> });
    VOICE_PARTICIPANTS.fill(|at| jsx! { <VoiceParticipantsList key={at.channel} guild={at.guild} channel={at.channel} /> });
    COLLAPSED_VOICE_PARTICIPANTS
        .fill(|(guild, channels)| jsx! { <CollapsedCategoryVoiceParticipants guild={guild} voiceChannels={channels} /> });
    COLLAPSED_VOICE_AVATARS.fill(|at| jsx! { <CollapsedChannelAvatarStack guild={at.guild} channel={at.channel} /> });
    TOGGLE_SELF_MUTE.fill(|()| voice_state_commands::toggle_self_mute());
    TOGGLE_SELF_DEAFEN.fill(|()| voice_state_commands::toggle_self_deaf());
    OWN_AUDIO.fill(|()| own_audio());
    VOICE_CONNECTION.fill(|()| {
        connection().with(|call| VoiceConnection { connected: call.connected, guild: call.guild, channel: call.channel })
    });
    CALL_FULLSCREEN.fill(|()| voice_call_fullscreen().is_active());
    CALL_FULLSCREEN_SCOPE_KEY.fill(|()| voice_call_fullscreen().active_scope_key());
    ACTIVE_CALL.fill(|channel| call_state().has_active_call(channel));
    JOIN_VOICE.fill(|join| join_voice::start_connection(Some(join.guild), join.channel, join.skip_confirm, Vec::new()));
    VOICE_USER_COUNT
        .fill(|voice| voice_states().get_all_voice_states_in_channel(Some(voice.guild), voice.channel).len() as u32);
    GUILD_VOICE_CALL_IS_EXPANDED
        .fill(|channel| compact_voice_call_height().get_expanded_for_key(&get_guild_voice_call_expansion_key(channel), true));
    INCOMING_CALL.fill(|()| presented_incoming_call().channel());
    VOICE_COMMAND.fill(voice_command);
    USE_CHANNEL_CALL.fill(|channel| use_channel_call(&channel));
    COMPACT_CALL_SURFACE.fill(channel_compact_call_surface);
    VOICE_CALL_VIEW.fill(|view| jsx! {
        <voice_call_view::VoiceCallView channel={view.channel} fullscreenRequest={view.fullscreen_request} onClose={view.on_close} />
    });
    CALL_STREAM_INFO
        .fill(|(channel, on_open_change)| jsx! { <CompactVoiceCallStreamHeaderInfo channel={channel} onOpenChange={on_open_change} /> });
    VOICE_E2EE_INDICATOR.fill(|channel| jsx! { <VoiceE2EEIndicator channel={channel} /> });
    USE_DIRECT_CALL.fill(|channel| use_direct_call(&channel));
    CALL_BUTTONS.fill(|channel| jsx! { <><VoiceCallButton channel={channel.clone()} /><VideoCallButton channel={channel} /></> });
    CALL_OVERLAYS.fill(|()| jsx! { <><VoiceReconnectionManager /><IncomingCallManager /><PiPOverlay /></> });
    CALL_PARTICIPANT.fill(|(channel, user)| call_utils::is_user_in_private_call(channel, user));
    START_CALL.fill(|channel| call_utils::request_start_call(channel, false, call_utils::CallKind::Voice));
    JOINABLE_CALL.fill(joinable_call);
    SHOW_CHAT_OF_CALL
        .fill(|channel| compact_voice_call_height().set_expanded_for_key(&get_guild_voice_call_expansion_key(channel), false, true));
    CALL_HIDES_TEXTAREA.fill(call_hides_textarea);
    VOICE_AUDIO_SETTINGS_MENU.fill(voice_audio_settings_menu);
    // Relay's core takes the sound of a shared window itself.
    ROUTE_MEDIA_FOR_SOUND_CAPTURE.fill(|_| None);
    USER_VOICE_ACTIVITIES.fill(user_voice_activities);
    USE_VOICE_JOIN.fill(use_voice_join);
    USE_STREAM_WATCH.fill(use_stream_watch);
    VOICE_PARTICIPANT_MENU_ITEM.fill(voice_participant_menu_item);
    COPY_VOICE_DIAGNOSTICS.fill(|()| copy_voice_diagnostics());
    CALL_ENCRYPTED.fill(|channel| connection().channel() == Some(channel) && is_channel_call_encrypted(channel));
}
