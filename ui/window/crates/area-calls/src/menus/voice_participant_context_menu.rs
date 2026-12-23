// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/VoiceParticipantContextMenu.tsx and items/VoiceParticipantMenuTypes.ts

use super::move_to_channel_submenu::{MoveToChannelSubmenu, Moved};
use super::participant_data::use_voice_participant_menu_data;
use super::relay_voice_member_menu_items::RelayVoiceMemberMenuItems;
use super::stream_menu::{remote_stream_menu, VoiceParticipantOwnStreamMenuTail};
use crate::components::screen_share_menus::ActiveScreenShareMenu;
use crate::engine::connection::connection;
use base::{tr, Id, Permissions};
use std::rc::Rc;
use ::state::permissions::permission::On;
use ::state::slots::{MenuFor, UserMenuItem, UserMenuItemKind, MANAGE_ROLES_MENU_ITEM, MUTE_DM_MENU_ITEM, USER_MENU_ITEM};
use ::state::{channels, guilds, permission, voice_states, User};
use ui::action_menu::{DataMenuRenderer, MenuGroup};
use ui::commands::context_menu_commands;
use view::prelude::*;

/// Where a menu about somebody in a call was opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuSurface {
    ParticipantList,
    CallTile,
    CallAvatar,
    ParticipantAvatarList,
    StreamSpectatorList,
}

/// Which picture of a person comes to the front on "Focus".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusOn {
    Camera,
    ScreenShare,
}

/// What the menu is about.
#[derive(Clone, PartialEq)]
pub enum MenuSource {
    Participant,
    ParticipantWith(FocusOn),
    Camera,
    OwnScreenShare,
    UnwatchedScreenShare { on_watch: Callback },
    WatchedScreenShare { on_stop_watching: Callback },
}

/// Several connections of one person in one tile.
#[derive(Clone, PartialEq)]
pub struct DeviceGroup {
    pub hidden_connection_count: usize,
    pub device_connection_count: usize,
    pub is_expanded: bool,
    pub on_toggle: Callback,
}

#[derive(Clone, PartialEq)]
pub struct VoiceParticipantMenu {
    pub user: Rc<User>,
    pub guild: Option<Id>,
    pub connection: Option<Str>,
    pub surface: MenuSurface,
    pub source: MenuSource,
    pub is_grouped_item: bool,
    pub is_parent_grouped_item: bool,
    pub group_contains_local_connection: bool,
    pub device_group: Option<DeviceGroup>,
}

pub fn open_voice_participant_menu(event: &MouseEvent, menu: VoiceParticipantMenu) {
    event.prevent_default();
    event.stop_propagation();
    let render = move |on_close: Callback| jsx! { <VoiceParticipantContextMenu menu={menu.clone()} onClose={on_close} /> };
    context_menu_commands::open_from_event(event, render, Default::default());
}

#[component]
fn VoiceParticipantContextMenu(menu: VoiceParticipantMenu, on_close: Callback) -> Node {
    match &menu.source {
        MenuSource::OwnScreenShare => {
            let tail = jsx! { <VoiceParticipantOwnStreamMenuTail guild={menu.guild} onClose={&on_close} /> };
            jsx! { <ActiveScreenShareMenu onClose={on_close} iconClassName="" tail={tail} /> }
        }
        MenuSource::UnwatchedScreenShare { on_watch } => {
            jsx! { <DataMenuRenderer groups={remote_stream_menu(Ok(on_watch.clone()), on_close)} /> }
        }
        MenuSource::WatchedScreenShare { on_stop_watching } => {
            jsx! { <DataMenuRenderer groups={remote_stream_menu(Err(on_stop_watching.clone()), on_close)} /> }
        }
        _ => jsx! { <PersonMenu menu={menu} onClose={on_close} /> },
    }
}

#[component]
fn PersonMenu(menu: VoiceParticipantMenu, on_close: Callback) -> Node {
    let data = use_voice_participant_menu_data(&menu, &on_close);
    let (asked, connections) = (&data.asked, &data.connections);
    let user = asked.user.id;
    let is_other_person = !asked.is_current_user && !asked.user.bot;
    let guild = asked.guild.and_then(|id| guilds().get_guild(id));

    let own = connection().state();
    let room = own.channel.map(|channel| {
        let states = voice_states().get_all_voice_states_in_channel(own.guild, channel);
        let room: Vec<Id> = states.iter().map(|state| state.user_id).collect();
        jsx! { <RelayVoiceMemberMenuItems user={user} room={room} onClose={&on_close} /> }
    });

    let conversation = own.channel.filter(|_| asked.guild.is_none()).and_then(|id| channels().get_channel(id)).filter(|channel| channel.is_dm());
    let auxiliary = (guild.is_some() || conversation.is_some() || is_other_person).then(|| {
        let invite = is_other_person.then(|| {
            USER_MENU_ITEM.call(UserMenuItem {
                kind: UserMenuItemKind::InviteToCommunity,
                user: asked.user.clone(),
                guild: asked.guild,
                on_close: on_close.clone(),
            })
        });
        let mute = conversation.map(|channel| MUTE_DM_MENU_ITEM.call(MenuFor { about: channel, on_close: on_close.clone() }));
        jsx! { <MenuGroup><LeftOut />{invite}{mute}</MenuGroup> }
    });

    let management = guild.and_then(|guild| {
        let has_roles = guild.roles.values().any(|role| !role.is_everyone());
        let can_manage_roles = permission().can(Permissions::MANAGE_ROLES, On::Guild(guild.id));
        let shows_role = |member: &::state::GuildMember| guild.roles.values().any(|role| !role.is_everyone() && member.has_role(role.id));
        let roles = asked.member.as_ref().filter(|member| has_roles && (can_manage_roles || shows_role(member)));
        let roles = roles.map(|_| MANAGE_ROLES_MENU_ITEM.call((guild.id, user)));
        let ids = || connections.of_user.iter().filter_map(|state| state.connection_id.cloned()).collect();
        let several = connections.of_user.len() > 1;
        let moved = [
            (menu.is_grouped_item && menu.connection.is_some())
                .then(|| (Moved::One(menu.connection.clone()), tr!("Move device to…"))),
            (menu.is_parent_grouped_item && several).then(|| (Moved::All(ids()), tr!("Move all devices to…"))),
            (connections.can_move_members && !menu.is_parent_grouped_item && !menu.is_grouped_item)
                .then(|| (Moved::One(menu.connection.clone()), tr!("Move to…"))),
        ];
        let moved = moved.into_iter().flatten().enumerate().map(|(index, (moved, label))| jsx! {
            <MoveToChannelSubmenu key={index} user={user} guild={guild.id} moved={moved} label={label} onClose={&on_close} />
        });
        let moved: Vec<Node> = moved.collect();
        (roles.is_some() || !moved.is_empty()).then(|| jsx! { <MenuGroup>{roles}{moved}</MenuGroup> })
    });
    jsx! {
        <>
            <DataMenuRenderer groups={data.leading} />
            {room}
            {auxiliary}
            {management}
            <DataMenuRenderer groups={data.trailing} />
        </>
    }
}

/// In place of what Relay does not offer: the group and its line stay, as in the present window.
#[component]
fn LeftOut() -> Node {
    Node::Empty
}
