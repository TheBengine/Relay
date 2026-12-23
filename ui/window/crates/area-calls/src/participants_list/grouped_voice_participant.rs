// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GroupedVoiceParticipant.tsx

use super::voice_participant_item::VoiceParticipantItem;
use super::VoiceStateIcons;
use crate::awaiting::{open_voice_participant_menu, with_stream_watch_hover, with_user_popout, MenuSource, MenuSurface, VoiceParticipantMenu};
use crate::components::voice_participant_display_state::{resolve_voice_participant_display_state, OwnState, VoiceParticipantDisplayState};
use crate::engine::connection::connection;
use crate::engine::stream_keys::get_stream_key;
use crate::engine::voice_participant_identity::build_voice_participant_identity;
use crate::hooks::stream_watch::{select_call_channel, use_stream_watch_state};
use crate::hooks::use_stream_watch_double_click::use_stream_watch_double_click;
use crate::relay::participants::participants;
use base::wire::VoiceState;
use base::{tr, Id};
use css::GroupedVoiceParticipant as styles;
use shared::avatar_with_presence::AvatarWithPresence;
use shared::use_context_menu_hover_state::use_context_menu_hover_state;
use std::rc::Rc;
use ::state::user::nickname_utils::get_nickname;
use ::state::voice::voice_permission_utils::is_participant_voice_permission_muted;
use ::state::{users, User};
use ui::utils::keyboard_utils::is_keyboard_activation_key;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// Somebody who is in the call with several devices.
#[component]
pub fn GroupedVoiceParticipant(user: Rc<User>, voice_states: Vec<Rc<VoiceState>>, guild: Id) -> Node {
    let expanded = use_state(|| false);
    let is_expanded = expanded.get();
    let is_current_user = users().current_user_id() == Some(user.id);
    let own_connection = connection().connection_id();
    let is_own = |state: &VoiceState| is_current_user && own_connection.is_some() && state.connection_id.cloned() == own_connection;
    let contains_own = voice_states.iter().any(|state| is_own(state));
    let row_ref = use_ref(|| None::<web::Element>);
    let is_menu_open = use_context_menu_hover_state(row_ref, true);

    let shown: Vec<(VoiceParticipantDisplayState, bool)> = voice_states
        .iter()
        .map(|state| {
            let participant = participants().get(user.id, &state.connection_id.cloned().unwrap_or_default());
            let muted = is_participant_voice_permission_muted(Some(state), Some(guild), state.channel_id.cloned(), is_current_user);
            let own = is_own(state).then(OwnState::now);
            (resolve_voice_participant_display_state(participant.as_ref(), Some(state), own, muted), muted)
        })
        .collect();
    let any = |is: fn(&VoiceParticipantDisplayState) -> bool| shown.iter().any(|(state, _)| is(state));
    let speaking = any(|state| state.speaking);
    let (camera_on, live) = (any(|state| state.camera_on), any(|state| state.streaming));
    let (guild_muted, guild_deaf) = (any(|state| state.guild_mute), any(|state| state.guild_deaf));
    let permission_muted = shown.iter().any(|(_, muted)| *muted);
    let all_self_muted = shown.iter().all(|(state, _)| state.self_mute);
    let all_self_deaf = shown.iter().all(|(state, _)| state.self_deaf);

    let streaming = voice_states.iter().zip(&shown).find(|(_, (state, _))| state.streaming).map(|(state, _)| state.clone());
    let stream_connection = streaming.as_ref().and_then(|state| state.connection_id.cloned());
    let stream_channel = streaming.as_ref().and_then(|state| state.channel_id.cloned());
    let stream_key = stream_connection.as_deref().map(|id| get_stream_key(Some(guild), stream_channel, id)).unwrap_or_default();
    let watch = use_stream_watch_state(stream_key.clone(), Some(guild), stream_channel);
    let identity = stream_connection.as_deref().map(|id| build_voice_participant_identity(user.id, id));
    let (on_click, on_double_click) = use_stream_watch_double_click(identity, Some(guild), stream_channel, watch, move || {
        select_call_channel(Some(guild), stream_channel)
    });

    let nickname = get_nickname(&user, guild, None);
    let source = if camera_on {
        MenuSource::ParticipantWithCamera
    } else if live {
        MenuSource::ParticipantWithScreenShare
    } else {
        MenuSource::Participant
    };
    let on_context_menu = with!((user, nickname) move |e: MouseEvent| {
        open_voice_participant_menu(&e, VoiceParticipantMenu {
            user: user.clone(),
            participant_name: nickname.clone(),
            guild: Some(guild),
            channel: None,
            connection: None,
            surface: MenuSurface::ParticipantList,
            source: source.clone(),
            is_grouped_item: true,
            is_parent_grouped_item: true,
            group_contains_local_connection: contains_own,
            device_group: None,
        });
    });
    let count = voice_states.len();
    let devices_label = if is_expanded {
        tr!("{count, plural, one {Hide # device} other {Hide # devices}}", count)
    } else {
        tr!("{count, plural, one {Show # device} other {Show # devices}}", count)
    };
    let row = jsx! {
        <div ref={row_ref}
            className={cx![
                styles::participantButton,
                speaking.then_some(styles::participantButtonSpeaking),
                is_menu_open.then_some(styles::participantButtonContextMenuActive)
            ]}
            role="button"
            tabIndex={0}
            aria-label={tr!("Open profile for {nickname}", nickname = &nickname)}
            onClick={on_click}
            onKeyDown={|e: KeyboardEvent| if is_keyboard_activation_key(&e.key()) { e.prevent_default() }}
            onContextMenu={on_context_menu}
            onDoubleClick={on_double_click}
            data-flx="app.grouped-voice-participant.participant-button.click">
            <div className={styles::avatarAndName} data-flx="app.grouped-voice-participant.avatar-and-name">
                <AvatarWithPresence user={&user} size={20} speaking={speaking} guildId={guild} />
                <div className={styles::nameContainer} data-flx="app.grouped-voice-participant.name-container">
                    <span className={cx![
                            styles::participantName,
                            speaking.then_some(styles::participantNameSpeaking),
                            (is_current_user && !speaking).then_some(styles::participantNameCurrent)
                        ]} data-flx="app.grouped-voice-participant.participant-name">
                        {&nickname}
                    </span>
                    <Tooltip text={&devices_label}>
                        <button type="button" aria-label={&devices_label} aria-expanded={is_expanded}
                            onClick={move |e: MouseEvent| {
                                e.stop_propagation();
                                expanded.update(|expanded| *expanded = !*expanded);
                            }}
                            className={styles::deviceCountButton}
                            data-flx="app.grouped-voice-participant.device-count-button.stop-propagation">
                            {format!("({count})")}
                        </button>
                    </Tooltip>
                </div>
            </div>
            <div className={styles::iconsAndToggle} data-flx="app.grouped-voice-participant.icons-and-toggle">
                <VoiceStateIcons
                    isSelfMuted={all_self_muted && !guild_muted && !permission_muted}
                    isSelfDeafened={all_self_deaf && !guild_deaf}
                    isGuildMuted={guild_muted}
                    isGuildDeafened={guild_deaf}
                    isPermissionMuted={permission_muted}
                    isCurrentUser={is_current_user}
                    isCameraOn={camera_on}
                    isScreenSharing={live}
                    className={styles::flexShrinkZero} />
            </div>
        </div>
    };
    let row = with_stream_watch_hover(stream_connection.is_some(), stream_key, Some(guild), stream_channel, row);
    let mut devices = voice_states.clone();
    devices.sort_by_key(|state| state.connection_id.cloned().unwrap_or_default().to_string());
    jsx! {
        <div className={styles::container} data-flx="app.grouped-voice-participant.container">
            {with_user_popout(user.id, Some(guild), "right-start", None, row)}
            {is_expanded.then(|| jsx! {
                <div className={styles::devicesContainer} data-flx="app.grouped-voice-participant.devices-container">
                    {devices.iter().enumerate().map(|(at, state)| jsx! {
                        <VoiceParticipantItem key={state.connection_id.cloned().unwrap_or_else(|| format!("{}-{at}", user.id).into())}
                            user={&user} voiceState={state.clone()} guild={guild} isGroupedItem={true} isCurrentUser={is_current_user}
                            isCurrentUserConnection={is_own(state)} />
                    }).collect::<Vec<_>>()}
                </div>
            })}
        </div>
    }
}
