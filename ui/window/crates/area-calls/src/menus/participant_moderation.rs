// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/VoiceParticipantMenuData.tsx: relationship, moderation, all devices

use super::participant_data::{closes, Asked, Connections};
use crate::commands::voice_state_commands::{
    bulk_deafen_connections, bulk_disconnect, bulk_mute_connections, bulk_turn_off_cameras, get_self_microphone_state,
};
use base::constants::account_tier_constants::tier_gated_actions;
use base::constants::user_constants::relationship_types;
use base::wire::Field;
use base::{tr, Id, Permissions};
use host::log::Logger;
use ::state::member::guild_member_commands::{self, set_voice_moderation, show_voice_member_moderation_failed_modal, MemberUpdateParams};
use ::state::member::member_pending_edits::MemberEditField;
use ::state::notification::sound_commands::play_sound;
use ::state::notification::sound_utils::SoundType;
use ::state::permissions::permission::On;
use ::state::slots::{
    ChangeRelationship, PersonAction, PersonActionKind, RelationshipChange, ReportAbout, CHANGE_RELATIONSHIP, OPEN_REPORT, PERSON_ACTION,
};
use ::state::user::account_gates::can_perform;
use ::state::{member_pending_edits, permission, relationships, runtime_config, users};
use ::state::guild::guild_moderation_capability_utils::GuildMemberModerationCapabilities;
use ui::action_menu::context_menu_icons::*;
use ui::action_menu::MenuEntry;
use view::prelude::*;

const LOGGER: Logger = Logger::new("VoiceParticipantMenuData");

fn person_action(asked: &Asked, kind: PersonActionKind) -> impl Fn() + 'static + use<> {
    let action = PersonAction { kind, user: asked.user.clone(), guild: asked.guild };
    closes(&asked.on_close, move || PERSON_ACTION.call(action.clone()))
}

/// Closes the menu, then asks; with Shift it is done at once.
fn relationship(asked: &Asked, change: RelationshipChange) -> impl Fn(MouseEvent) + 'static + use<> {
    let (on_close, user) = (asked.on_close.clone(), asked.user.id);
    move |event: MouseEvent| {
        let bypass_confirm = event.shift_key();
        on_close.run();
        CHANGE_RELATIONSHIP.call(ChangeRelationship { user, change, bypass_confirm });
    }
}

pub fn relationship_actions(asked: &Asked) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    let user = &asked.user;
    if let Some(guild) = asked.guild.filter(|_| !asked.is_current_user && asked.member.is_some()) {
        if permission().can(Permissions::MANAGE_NICKNAMES, On::Guild(guild)) {
            entries.push(
                MenuEntry::action(tr!("Change nickname"), person_action(asked, PersonActionKind::ChangeNickname))
                    .icon(jsx! { <ChangeNicknameIcon /> }),
            );
        }
    }
    if asked.is_current_user {
        return entries;
    }
    let kind = relationships().get_relationship(user.id).map(|known| known.kind);
    if !runtime_config().friends_disabled() {
        match kind {
            Some(relationship_types::FRIEND) => entries.push(
                MenuEntry::action(tr!("Remove friend"), relationship(asked, RelationshipChange::RemoveFriend))
                    .icon(jsx! { <RemoveFriendIcon /> }),
            ),
            Some(relationship_types::INCOMING_REQUEST) => {
                entries.push(
                    MenuEntry::action(tr!("Accept friend request"), relationship(asked, RelationshipChange::AcceptRequest))
                        .icon(jsx! { <AcceptFriendRequestIcon /> }),
                );
                entries.push(
                    MenuEntry::action(tr!("Ignore friend request"), relationship(asked, RelationshipChange::IgnoreRequest))
                        .icon(jsx! { <IgnoreFriendRequestIcon /> }),
                );
            }
            Some(relationship_types::OUTGOING_REQUEST | relationship_types::BLOCKED) => {}
            _ => {
                let may = can_perform(users().current_user().as_deref(), tier_gated_actions::FRIEND_REQUEST, false).allowed;
                if !user.bot && may {
                    let (id, change) = (user.id, RelationshipChange::SendRequest);
                    let send = move || CHANGE_RELATIONSHIP.call(ChangeRelationship { user: id, change, bypass_confirm: false });
                    entries.push(MenuEntry::action(tr!("Add friend"), send).icon(jsx! { <SendFriendRequestIcon /> }));
                }
            }
        }
    }
    if !user.system {
        let icon = jsx! { <BlockUserIcon /> };
        entries.push(if kind == Some(relationship_types::BLOCKED) {
            MenuEntry::action(tr!("Unblock"), relationship(asked, RelationshipChange::Unblock)).icon(icon)
        } else {
            MenuEntry::action(tr!("Block"), relationship(asked, RelationshipChange::Block)).icon(icon).danger()
        });
        let about = ReportAbout::User { user: user.clone(), guild: asked.guild };
        let report = closes(&asked.on_close, move || OPEN_REPORT.call(about.clone()));
        entries.push(MenuEntry::action(tr!("Report"), report).icon(jsx! { <ReportMessageIcon /> }).danger());
    }
    entries
}

fn disconnect_all(asked: &Asked, ids: &[Str]) -> MenuEntry {
    let ids = ids.to_vec();
    let on_close = asked.on_close.clone();
    let run = move || {
        bulk_disconnect(&ids);
        on_close.run();
    };
    MenuEntry::action(tr!("Disconnect all devices"), run).icon(jsx! { <DisconnectIcon /> }).danger()
}

/// Of the line that stands for several devices: what is done to all of them. For oneself, and for who may move others.
pub fn bulk_actions(asked: &Asked, connections: &Connections, may: &GuildMemberModerationCapabilities) -> (Vec<MenuEntry>, Vec<MenuEntry>) {
    let ids: Vec<Str> = connections.of_user.iter().filter_map(|state| state.connection_id.cloned()).collect();
    if !asked.is_parent_grouped_item || ids.len() < 2 || asked.guild.is_none() {
        return (Vec::new(), Vec::new());
    }
    if !asked.is_current_user {
        let can = connections.can_move_members && may.hierarchy.can_manage_target(asked.user.id);
        return (Vec::new(), if can { vec![disconnect_all(asked, &ids)] } else { Vec::new() });
    }
    if !connections.is_current_user_connected {
        return (Vec::new(), Vec::new());
    }
    let all_muted = ids.iter().all(|id| get_self_microphone_state(Some(id)).muted);
    let all_deafened = connections.of_user.iter().all(|state| state.self_deaf.or(false));
    let on_close = asked.on_close.clone();
    let mute = with!((on_close, ids) move || {
        bulk_mute_connections(&ids, !all_muted);
        play_sound(if all_muted { SoundType::Unmute } else { SoundType::Mute }, false);
        on_close.run();
    });
    let deafen = with!((on_close, ids) move || {
        bulk_deafen_connections(&ids, !all_deafened);
        play_sound(if all_deafened { SoundType::Undeaf } else { SoundType::Deaf }, false);
        on_close.run();
    });
    let cameras = with!((on_close, ids) move || {
        bulk_turn_off_cameras(&ids);
        on_close.run();
    });
    let entries = vec![
        MenuEntry::action(if all_muted { tr!("Unmute all devices") } else { tr!("Mute all devices") }, mute).icon(jsx! { <SelfMuteIcon /> }),
        MenuEntry::action(if all_deafened { tr!("Undeafen all devices") } else { tr!("Deafen all devices") }, deafen)
            .icon(jsx! { <SelfDeafenIcon /> }),
        MenuEntry::action(tr!("Turn off all device cameras"), cameras).icon(jsx! { <BulkTurnOffCameraIcon /> }),
        disconnect_all(asked, &ids),
    ];
    (entries, Vec::new())
}

fn voice_moderation(guild: Id, user: Id, field: MemberEditField, label: Str, confirmed: bool, sounds: [SoundType; 2]) -> MenuEntry {
    let [on_sound, off_sound] = sounds;
    let icon = if field == MemberEditField::Mute { jsx! { <GuildMuteIcon /> } } else { jsx! { <GuildDeafenIcon /> } };
    let is_on = member_pending_edits().value(guild, user, field, confirmed);
    let set = move |on: bool| {
        set_voice_moderation(guild, user, field, on);
        play_sound(if on { on_sound } else { off_sound }, false);
    };
    MenuEntry::checkbox(label, is_on, set).icon(icon)
}

pub fn moderation_actions(asked: &Asked, connections: &Connections, may: &GuildMemberModerationCapabilities) -> Vec<MenuEntry> {
    let (Some(guild), Some(member)) = (asked.guild, &asked.member) else { return Vec::new() };
    let user = asked.user.id;
    let can = |what| permission().can(what, On::Guild(guild));
    let can_manage = may.hierarchy.can_manage_target(user);
    let mut entries = Vec::new();
    if asked.is_current_user || can_manage {
        if can(Permissions::MUTE_MEMBERS) {
            let sounds = [SoundType::Mute, SoundType::Unmute];
            entries.push(voice_moderation(guild, user, MemberEditField::Mute, tr!("Community mute"), member.mute, sounds));
        }
        if can(Permissions::DEAFEN_MEMBERS) {
            let sounds = [SoundType::Deaf, SoundType::Undeaf];
            entries.push(voice_moderation(guild, user, MemberEditField::Deaf, tr!("Community deafen"), member.deaf, sounds));
        }
    }
    if !asked.is_current_user && connections.can_move_members && can_manage && !asked.is_parent_grouped_item {
        let (connection, on_close) = (asked.connection.clone(), asked.on_close.clone());
        let label = if connection.is_some() { tr!("Disconnect device") } else { tr!("Disconnect") };
        let disconnect = move || {
            let (connection, on_close) = (connection.clone(), on_close.clone());
            view::spawn(async move {
                let params = MemberUpdateParams {
                    channel_id: Field::Null,
                    connection_id: connection.map_or(Field::Absent, Field::Is),
                    ..Default::default()
                };
                if let Err(error) = guild_member_commands::update(guild, user, params).await {
                    LOGGER.error(format!("Failed to disconnect participant: {}", error.text()));
                    show_voice_member_moderation_failed_modal(&error, tr!("Disconnect"));
                }
                on_close.run();
            });
        };
        entries.push(MenuEntry::action(label, disconnect).icon(jsx! { <DisconnectIcon /> }).danger());
    }
    if may.can_timeout {
        let icon = jsx! { <TimeoutIcon /> };
        entries.push(if member.is_timed_out() {
            MenuEntry::action(tr!("Remove timeout"), person_action(asked, PersonActionKind::RemoveTimeout)).icon(icon)
        } else {
            MenuEntry::action(tr!("Timeout"), person_action(asked, PersonActionKind::Timeout)).icon(icon).danger()
        });
    }
    if may.can_kick {
        let kick = person_action(asked, PersonActionKind::Kick);
        entries.push(MenuEntry::action(tr!("Kick member"), kick).icon(jsx! { <KickMemberIcon /> }).danger());
    }
    if may.can_ban {
        let ban = person_action(asked, PersonActionKind::Ban);
        entries.push(MenuEntry::action(tr!("Ban member"), ban).icon(jsx! { <BanMemberIcon /> }).danger());
    }
    entries
}
