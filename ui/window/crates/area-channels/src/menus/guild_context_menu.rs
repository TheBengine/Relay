// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/GuildContextMenu.tsx, items/GuildMenuData.tsx and items/GuildMenuItems.tsx.
// Left out: what Relay does not offer (privacy and profile per community, reports, ids) and the developer's lines

use crate::channel::{category_create_modal, channel_create_modal};
use crate::guild::guild_menu_state::{can_access_guild_settings, set_hide_muted_channels};
use crate::guild::leave_guild::leave_guild;
use crate::invite::{invite_modal, invite_utils};
use base::constants::notification_constants::message_notifications;
use base::wire::{Field, UserGuildSettings};
use base::{tr, Id, Permissions};
use shared::guild_settings_tabs::get_available_guild_settings_tabs;
use shared::mute_options::{create_mute_config, get_muted_text};
use shared::mute_target_menu_item::MuteTargetMenuItem;
use shared::unread_badges_submenu::unread_badges_submenu;
use state::forum::forum_read_state::has_forum_unread;
use state::navigation::{router_utils, routes};
use state::permissions::permission::On;
use state::read_state::read_state_commands::bulk_ack_channels;
use state::relay::relay_guild_admin::relay_leave;
use state::threads::unread_threads::get_unread_thread_ids;
use state::user::user_guild_settings_commands::{update_guild_settings, update_unread_badges_level};
use state::{advanced_settings, channels, permission, read_states, slots, user_guild_settings, users, Guild};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{
    CreateCategoryIcon, CreateChannelIcon, InviteIcon, LeaveIcon, MarkAsReadIcon, NotificationSettingsIcon, SettingsIcon,
};
use ui::action_menu::{menu_group, DataMenuRenderer, MenuData, MenuEntry, MenuGroup};
use view::prelude::*;

pub fn has_guild_unread(guild: Id) -> bool {
    let is_unread = |one: &Rc<state::Channel>| if one.is_thread_only() { has_forum_unread(one) } else { read_states().has_unread(one.id) };
    channels().get_guild_channels(guild).iter().any(is_unread) || !get_unread_thread_ids(guild).is_empty()
}

pub fn mark_guild_as_read(guild: Id) {
    let ids: Vec<Id> = rx::untracked(|| {
        let all = channels().get_guild_channels(guild);
        let unread = all.iter().map(|one| one.id).filter(|id| read_states().is_unread_or_mentioned(*id));
        unread.chain(get_unread_thread_ids(guild)).collect()
    });
    if !ids.is_empty() {
        view::spawn(async move { bulk_ack_channels(&ids).await });
    }
}

fn settings_tabs(guild: Id, on_close: Callback) -> Vec<MenuEntry> {
    let entry = |tab: shared::guild_settings_tabs::GuildSettingsTab| {
        let open = with!((on_close) move || {
            on_close.run();
            if tab.id == "members" {
                router_utils::transition_to(routes::guild_members(guild));
            } else {
                slots::OPEN_GUILD_SETTINGS.call((guild, Some(tab.id)));
            }
        });
        MenuEntry::action(tab.label, open).id(tab.id)
    };
    get_available_guild_settings_tabs(guild).into_iter().map(entry).collect()
}

fn guild_menu_data(guild: &Guild, was_unread: bool, on_close: Callback) -> MenuData {
    let id = guild.id;
    // Closes the menu, then does it.
    let then = |act: fn(Id)| {
        let on_close = on_close.clone();
        move || {
            on_close.run();
            act(id);
        }
    };
    let invitable = invite_utils::get_invitable_channel_id(id);
    let invitable = invitable.filter(|channel| invite_utils::can_invite_to_channel(Some(*channel), Some(id)));
    let invite = invitable.map(|channel| {
        let open = with!((on_close) move || {
            on_close.run();
            invite_modal::open(channel);
        });
        MenuEntry::action(tr!("Invite members"), open).icon(jsx! { <InviteIcon size={20} /> })
    });
    let settings = user_guild_settings().get_settings_for_scope(Some(id));
    let can_manage_channels = permission().can(Permissions::MANAGE_CHANNELS, On::either(None, Some(id)));
    let badges = settings.unread_badges.map_or(message_notifications::INHERIT, i64::from);
    vec![
        menu_group![
            was_unread.then(|| {
                MenuEntry::action(tr!("Mark as read"), then(mark_guild_as_read)).icon(jsx! { <MarkAsReadIcon size={20} /> })
            }),
            invite,
            can_access_guild_settings(id).then(|| {
                MenuEntry::submenu(tr!("Community settings"), settings_tabs(id, on_close.clone()))
                    .icon(jsx! { <SettingsIcon size={20} /> })
                    .on_select(then(|id| slots::OPEN_GUILD_SETTINGS.call((id, None))))
            }),
            can_manage_channels.then(|| {
                MenuEntry::action(tr!("Create channel"), then(|id| channel_create_modal::open(id, None)))
                    .icon(jsx! { <CreateChannelIcon size={20} /> })
            }),
            can_manage_channels.then(|| {
                MenuEntry::action(tr!("Create category"), then(category_create_modal::open)).icon(jsx! { <CreateCategoryIcon size={20} /> })
            }),
        ],
        menu_group![
            MenuEntry::action(tr!("Notification settings"), then(|id| slots::OPEN_GUILD_NOTIFICATION_SETTINGS.call(id)))
                .icon(jsx! { <NotificationSettingsIcon size={20} /> }),
            advanced_settings().unread_badge_customization_enabled().then(|| {
                unread_badges_submenu(badges, tr!("Default"), move |level| update_unread_badges_level(Some(id), level, None, true))
            }),
        ],
        menu_group![MenuEntry::checkbox(tr!("Hide muted channels"), settings.hide_muted_channels, move |hidden| {
            set_hide_muted_channels(id, hidden);
        })],
        menu_group![(!guild.is_owner(users().current_user_id())).then(|| {
            MenuEntry::action(relay_leave::MENU, then(leave_guild)).icon(jsx! { <LeaveIcon size={20} /> }).danger()
        })],
    ]
}

#[component]
pub fn MuteCommunityMenuItem(guild: Id, on_close: Callback) -> Node {
    let settings = user_guild_settings().get_settings_for_scope(Some(guild));
    let muted_text = get_muted_text(settings.muted, settings.mute_config.as_ref());
    let mute = with!((on_close) move |duration: Option<f64>| {
        let updates = UserGuildSettings { muted: Field::Is(true), mute_config: create_mute_config(duration), ..Default::default() };
        update_guild_settings(Some(guild), &updates, true);
        on_close.run();
    });
    let unmute = move || {
        let updates = UserGuildSettings { muted: Field::Is(false), mute_config: Field::Null, ..Default::default() };
        update_guild_settings(Some(guild), &updates, true);
        on_close.run();
    };
    jsx! {
        <MuteTargetMenuItem show_unmute={settings.muted} muted_text={muted_text} mute_label={tr!("Mute community")}
            unmute_label={tr!("Unmute community")} on_mute={mute} on_unmute={unmute} />
    }
}

#[component]
pub fn GuildContextMenu(guild: Rc<Guild>, on_close: Callback) -> Node {
    let id = guild.id;
    // Stays while the menu is open, though everything may be read meanwhile.
    let was_unread = use_memo(id, move || rx::untracked(|| has_guild_unread(id)));
    jsx! {
        <>
            <DataMenuRenderer groups={guild_menu_data(&guild, was_unread, on_close.clone())} />
            <MenuGroup><MuteCommunityMenuItem guild={id} on_close={on_close} /></MenuGroup>
        </>
    }
}
