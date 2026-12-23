// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceParticipantAvatarList.tsx (useVoiceParticipantAvatarEntries)

use super::voice_participant_display_state::{resolve_voice_participant_display_state, OwnState};
use crate::awaiting::{open_voice_participant_menu, MenuSource, MenuSurface, VoiceParticipantMenu};
use crate::engine::connection::connection;
use crate::engine::local_audio::effective_audio;
use crate::relay::participants::participants;
use base::{tr, Id, Str};
use std::rc::Rc;
use ::state::user::nickname_utils::{get_nickname, NameScope};
use ::state::voice::voice_participant_sort_utils::{sort_voice_participant_items_with_snapshot, VoiceParticipantSortSnapshot};
use ::state::voice::voice_permission_utils::is_participant_voice_permission_muted;
use ::state::{users, voice_states, User};
use view::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub struct VoiceParticipantAvatarEntry {
    pub user: Rc<User>,
    pub connection: Str,
    pub speaking: bool,
    pub has_camera: bool,
    pub has_screen_share: bool,
    pub is_local: bool,
    pub self_mute: bool,
    pub self_deaf: bool,
}
impl VoiceParticipantAvatarEntry {
    pub fn key(&self) -> Str {
        format!("{}:{}", self.user.id, self.connection).into()
    }
}

/// Everybody in the call of a channel, each connection by itself, in the order of their names.
pub fn use_voice_participant_avatar_entries(guild: Option<Id>, channel: Option<Id>) -> Vec<VoiceParticipantAvatarEntry> {
    let snapshot = use_ref(VoiceParticipantSortSnapshot::default);
    let Some(channel) = channel else { return Vec::new() };
    let own_connection = connection().connection_id();
    let own = OwnState { self_mute: effective_audio().mute, ..OwnState::now() };
    let entries: Vec<_> = voice_states()
        .get_all_voice_states_in_channel(guild, channel)
        .iter()
        .filter_map(|state| {
            let user = users().get_user(state.user_id)?;
            let connection = state.connection_id.cloned().unwrap_or_default();
            let participant = participants().get(user.id, &connection);
            let is_local = own_connection.as_ref() == Some(&connection);
            let muted = is_participant_voice_permission_muted(Some(state), guild, Some(channel), is_local);
            let shown = resolve_voice_participant_display_state(participant.as_ref(), Some(state), is_local.then_some(own), muted);
            Some(VoiceParticipantAvatarEntry {
                user,
                connection,
                speaking: shown.speaking,
                has_camera: participant.as_ref().is_some_and(|it| it.camera),
                has_screen_share: participant.as_ref().is_some_and(|it| it.screen_share),
                is_local,
                self_mute: shown.self_mute || shown.guild_mute,
                self_deaf: shown.self_deaf || shown.guild_deaf,
            })
        })
        .collect();
    snapshot.update(|snapshot| {
        sort_voice_participant_items_with_snapshot(entries, snapshot, guild, Some(channel), |entry| (entry.key(), entry.user.id))
    })
}

pub(super) fn open_entry_menu(event: &MouseEvent, entry: &VoiceParticipantAvatarEntry, guild: Option<Id>, channel: Option<Id>) {
    let name = display_name(&entry.user, guild, channel);
    open_voice_participant_menu(event, VoiceParticipantMenu {
        user: entry.user.clone(),
        participant_name: if name.is_empty() { tr!("Unknown user") } else { name },
        guild,
        channel,
        connection: Some(entry.connection.clone()),
        surface: MenuSurface::ParticipantAvatarList,
        source: MenuSource::Participant,
        is_grouped_item: false,
        is_parent_grouped_item: false,
        group_contains_local_connection: false,
        device_group: None,
    });
}

pub(crate) fn display_name(user: &User, guild: Option<Id>, channel: Option<Id>) -> Str {
    get_nickname(user, guild.map_or(NameScope::NoGuild, NameScope::Guild), channel)
}
