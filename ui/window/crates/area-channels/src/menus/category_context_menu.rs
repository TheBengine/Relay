// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/CategoryContextMenu.tsx, items/CategoryMenuData.tsx and items/CategoryMenuItems.tsx.
// Left out: the copied id, which Relay does not offer, and the developer's lines

use super::menu_actions::delete_channel;
use base::constants::channel_constants::channel_types;
use base::wire::{self, Field};
use base::{tr, Id, Permissions};
use ui::dialogs::alerts::DeleteSubject;
use shared::mute_options::{create_mute_config, get_muted_text};
use shared::mute_target_menu_item::MuteTargetMenuItem;
use state::read_state::read_state_commands::ack;
use state::user::user_guild_settings_commands::{toggle_all_categories_collapsed, toggle_channel_collapsed, update_channel_override};
use state::{channels, permission, read_states, slots, user_guild_settings, Channel};
use std::rc::Rc;
use ui::action_menu::context_menu_icons::{CollapseCategoryIcon, DeleteIcon, MarkAsReadIcon, SettingsIcon};
use ui::action_menu::{menu_group, DataMenuRenderer, MenuData, MenuEntry, MenuGroup};
use view::prelude::*;

fn channels_in(guild: Id, category: Id) -> Vec<Id> {
    let all = channels().get_guild_channels(guild);
    let inside = all.iter().filter(|one| one.parent_id == Some(category) && one.kind != channel_types::GUILD_CATEGORY);
    inside.map(|one| one.id).collect()
}

fn ask_to_delete(category: &Channel, guild: Id) {
    let name = category.name.clone().unwrap_or_default();
    let description = match rx::untracked(|| channels_in(guild, category.id).len()) {
        0 => tr!("Delete the category \"{categoryName}\"? Can't be undone.", categoryName = name),
        1 => tr!(
            "Are you sure you want to delete the category \"{categoryName}\"? The channel inside will be moved to the top of the channel list.",
            categoryName = name
        ),
        count => tr!(
            "Are you sure you want to delete the category \"{categoryName}\"? All {channelCount} channels inside will be moved to the top of the channel list.",
            categoryName = name,
            channelCount = count
        ),
    };
    delete_channel(category.id, description, DeleteSubject::Category);
}

fn category_menu_data(category: Rc<Channel>, guild: Id, on_close: Callback) -> MenuData {
    let id = category.id;
    let inside = channels_in(guild, id);
    let has_unread = inside.iter().any(|one| read_states().has_unread(*one));
    let all = channels().get_guild_channels(guild);
    let categories: Vec<Id> = all.iter().filter(|one| one.kind == channel_types::GUILD_CATEGORY).map(|one| one.id).collect();
    let is_closed = |id: Id| user_guild_settings().is_channel_section_collapsed(Some(guild), id);
    let collapsed = is_closed(id);
    let all_collapsed = !categories.is_empty() && categories.iter().all(|one| is_closed(*one));
    let and_close = |act: Callback| {
        let on_close = on_close.clone();
        move || {
            act.run();
            on_close.run();
        }
    };
    let close_and = |act: Callback| {
        let on_close = on_close.clone();
        move || {
            on_close.run();
            act.run();
        }
    };
    let read = and_close(Callback::new(move |()| inside.iter().for_each(|one| ack(*one, true, true))));
    let toggle = and_close(Callback::new(move |()| toggle_channel_collapsed(Some(guild), id)));
    let toggle_all = and_close(Callback::new(move |()| toggle_all_categories_collapsed(Some(guild), &categories)));
    let can_manage = permission().can(Permissions::MANAGE_CHANNELS, &*category);
    let mut groups = vec![
        menu_group![MenuEntry::action(tr!("Mark as read"), read).icon(jsx! { <MarkAsReadIcon size={20} /> }).disabled(!has_unread)],
        menu_group![
            MenuEntry::action(if collapsed { tr!("Expand category") } else { tr!("Collapse category") }, toggle)
                .icon(jsx! { <CollapseCategoryIcon collapsed={collapsed} size={20} /> }),
            MenuEntry::action(if all_collapsed { tr!("Expand all categories") } else { tr!("Collapse all categories") }, toggle_all)
                .icon(jsx! { <CollapseCategoryIcon collapsed={all_collapsed} size={20} /> }),
        ],
    ];
    if can_manage {
        let edit = close_and(Callback::new(move |()| slots::OPEN_CHANNEL_SETTINGS.call((id, None))));
        let delete = close_and(Callback::new(with!((category) move |()| ask_to_delete(&category, guild))));
        groups.push(menu_group![
            MenuEntry::action(tr!("Edit category"), edit).icon(jsx! { <SettingsIcon size={20} /> }),
            MenuEntry::action(tr!("Delete category"), delete).icon(jsx! { <DeleteIcon size={20} /> }).danger(),
        ]);
    }
    groups
}

#[component]
fn MuteCategoryMenuItem(category: Id, guild: Id, on_close: Callback) -> Node {
    let over = user_guild_settings().get_channel_override(Some(guild), category);
    let muted = over.as_ref().is_some_and(|over| over.muted);
    let muted_text = get_muted_text(muted, over.as_ref().and_then(|over| over.mute_config.as_ref()));
    let mute = with!((on_close) move |duration: Option<f64>| {
        let updates = wire::ChannelOverride {
            muted: Field::Is(true),
            mute_config: create_mute_config(duration),
            collapsed: Field::Is(true),
            ..Default::default()
        };
        update_channel_override(Some(guild), category, Some(&updates), true);
        on_close.run();
    });
    let unmute = move || {
        let updates = wire::ChannelOverride { muted: Field::Is(false), mute_config: Field::Null, ..Default::default() };
        update_channel_override(Some(guild), category, Some(&updates), true);
        on_close.run();
    };
    jsx! {
        <MuteTargetMenuItem show_unmute={muted_text.is_some()} muted_text={muted_text} mute_label={tr!("Mute category")}
            unmute_label={tr!("Unmute category")} on_mute={mute} on_unmute={unmute} />
    }
}

#[component]
pub fn CategoryContextMenu(category: Rc<Channel>, on_close: Callback) -> Node {
    let Some(guild) = category.guild_id else { return Node::Empty };
    jsx! {
        <>
            <DataMenuRenderer groups={category_menu_data(category.clone(), guild, on_close.clone())} />
            <MenuGroup><MuteCategoryMenuItem category={category.id} guild={guild} on_close={on_close} /></MenuGroup>
        </>
    }
}
