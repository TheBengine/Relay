// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/events/GuildMember*.ts

use crate::user::user_settings::normalize_status;
use crate::*;
use base::Str;
use host::gateway::event;
use std::rc::Rc;

pub(super) fn handle_guild_member_add(data: &event::GuildMember) {
    let Some(user) = data.member.user.value() else { return };
    let (guild_id, user_id) = (data.guild_id, user.id);
    users().handle_user_update(user, false);
    guild_members().handle_member_add(guild_id, &data.member);
    permission().handle_guild_member_update(user_id);
    guild_verification().handle_guild_member_update(guild_id);
    presence().handle_guild_member_add(guild_id, user_id);
    member_search().handle_member_add(guild_id, user_id);
    user_profile().handle_guild_member_add(user_id);
}

pub(super) fn handle_guild_member_update(data: &event::GuildMember) {
    let Some(user) = data.member.user.value() else { return };
    let (guild_id, user_id) = (data.guild_id, user.id);
    users().handle_user_update(user, false);
    guild_members().handle_member_add(guild_id, &data.member);
    member_pending_edits().observe_echo(guild_id, user_id);
    permission().handle_guild_member_update(user_id);
    //LATER guild_read_state().handle_guild_member_update(user_id, guild_id);
    presence().handle_guild_member_update(guild_id, user_id);
    //LATER messaging_messages().handle_guild_member_update(guild_id, &data.member);
    guild_verification().handle_guild_member_update(guild_id);
    member_search().handle_member_update(guild_id, user_id);
}

pub(super) fn handle_guild_member_remove(data: &event::GuildUser) {
    let (guild_id, user_id) = (data.guild_id, data.user.id);
    users().handle_user_update(&data.user, false);
    member_search().handle_member_remove(guild_id, user_id);
    guild_members().handle_member_remove(guild_id, user_id);
    permission().handle_guild_member_update(user_id);
    presence().handle_guild_member_remove(guild_id, user_id);
    user_profile().handle_guild_member_remove(user_id);
}

pub(super) fn handle_guild_members_chunk(data: &event::GuildMembersChunk) {
    let guild_id = data.guild_id;
    for user in data.members.iter().filter_map(|member| member.user.value()) {
        users().handle_user_update(user, false);
    }
    guild_members().handle_members_chunk(data);
    if let Some(me) = users().current_user_id() {
        if data.members.iter().any(|member| member.user.value().is_some_and(|user| user.id == me)) {
            permission().handle_guild_member_update(me);
            //LATER guild_read_state().handle_guild_member_update(me, guild_id);
        }
    }
    let records: Vec<_> = data.members.iter().map(|member| Rc::new(GuildMember::new(guild_id, member))).collect();
    member_search().handle_members_chunk(guild_id, &records);
    let updates: Vec<(base::Id, Str)> = data
        .presences
        .iter()
        .filter_map(|presence| {
            let status = presence.status.value().filter(|status| !status.is_empty())?;
            Some((presence.user.value()?.id, normalize_status(Some(status))))
        })
        .collect();
    if !updates.is_empty() {
        transient_presence().update_presences(&updates);
    }
}
