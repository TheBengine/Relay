// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/FavoritesGuildContextMenu.tsx, FavoritesChannelListContextMenu.tsx and FavoritesCategoryContextMenu.tsx

use super::{add_favorite_channel_modal, favorite_name_modals};
use base::wire::{Field, UserGuildSettings};
use base::{tr, Id};
use state::messaging::favorites::{favorites, FavoriteCategory};
use state::messaging::favorites_commands::confirm_hide_favorites;
use state::user::user_guild_settings_commands::update_guild_settings;
use state::user_guild_settings;
use ui::action_menu::context_menu_icons::{
    CollapseIcon, CreateCategoryIcon, CreateChannelIcon, DeleteIcon, EditSimpleIcon, ExpandIcon, HideIcon, MuteIcon,
};
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem};
use view::prelude::*;

/// Of the star in the rail and of the sidebar's header.
#[component]
pub fn FavoritesGuildContextMenu(on_close: Callback) -> Node {
    let is_muted = user_guild_settings().get_settings_for_scope(Some(Id::FAVORITES)).muted;
    let mute = with!((on_close) move || {
        update_guild_settings(Some(Id::FAVORITES), &UserGuildSettings { muted: Field::Is(!is_muted), ..Default::default() }, false);
        on_close.run();
    });
    let hide = move || {
        on_close.run();
        confirm_hide_favorites(None);
    };
    jsx! {
        <>
            <MenuGroup>
                <MenuItem icon={jsx! { <MuteIcon /> }} onClick={mute}>
                    {if is_muted { tr!("Unmute favourites") } else { tr!("Mute favourites") }}
                </MenuItem>
            </MenuGroup>
            <MenuGroup>
                <MenuItem icon={jsx! { <HideIcon /> }} onClick={hide} danger>{tr!("Hide favourites")}</MenuItem>
            </MenuGroup>
        </>
    }
}

/// Beside the channels.
#[component]
pub fn FavoritesChannelListContextMenu(on_close: Callback) -> Node {
    let add_channel = with!((on_close) move || {
        on_close.run();
        add_favorite_channel_modal::open(None);
    });
    let create_category = move || {
        on_close.run();
        favorite_name_modals::open_create_category();
    };
    jsx! {
        <>
            <MenuGroup>
                <CheckboxItem checked={favorites().hide_muted_channels()} onCheckedChange={|hides: bool| favorites().set_hide_muted_channels(hides)}>
                    {tr!("Hide muted channels")}
                </CheckboxItem>
            </MenuGroup>
            <MenuGroup>
                <MenuItem icon={jsx! { <CreateChannelIcon /> }} onClick={add_channel}>{tr!("Add channel")}</MenuItem>
                <MenuItem icon={jsx! { <CreateCategoryIcon /> }} onClick={create_category}>{tr!("Create category")}</MenuItem>
            </MenuGroup>
        </>
    }
}

#[component]
pub fn FavoritesCategoryContextMenu(category: FavoriteCategory, on_close: Callback) -> Node {
    let id = category.id.clone();
    let is_collapsed = favorites().is_category_collapsed(&id);
    let add_channel = with!((on_close, id) move || {
        on_close.run();
        add_favorite_channel_modal::open(Some(id.clone()));
    });
    let rename = with!((on_close, id) move || {
        on_close.run();
        favorite_name_modals::open_rename(category.name.clone(), with!((id) move |name| favorites().rename_category(&id, name)));
    });
    let toggle = with!((on_close, id) move || {
        favorites().toggle_category_collapsed(&id);
        on_close.run();
    });
    let remove = move || {
        favorites().remove_category(&id);
        on_close.run();
    };
    let (toggle_icon, toggle_label) = if is_collapsed {
        (jsx! { <ExpandIcon /> }, tr!("Expand category"))
    } else {
        (jsx! { <CollapseIcon /> }, tr!("Collapse category"))
    };
    jsx! {
        <>
            <MenuGroup>
                <MenuItem icon={jsx! { <CreateChannelIcon /> }} onClick={add_channel}>{tr!("Add channel")}</MenuItem>
                <MenuItem icon={jsx! { <EditSimpleIcon /> }} onClick={rename}>{tr!("Rename category")}</MenuItem>
            </MenuGroup>
            <MenuGroup><MenuItem icon={toggle_icon} onClick={toggle}>{toggle_label}</MenuItem></MenuGroup>
            <MenuGroup><MenuItem icon={jsx! { <DeleteIcon /> }} onClick={remove} danger>{tr!("Delete category")}</MenuItem></MenuGroup>
        </>
    }
}
