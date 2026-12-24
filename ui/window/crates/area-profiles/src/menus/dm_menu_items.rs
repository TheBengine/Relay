// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/action_menu/items/ChannelMenuItems.tsx (MarkChannelAsRead, FavoriteChannel), for direct conversations

use base::{tr, Id};
use state::read_state::read_state_commands;
use state::{favorites, read_states};
use ui::accessibility::accessibility_store::accessibility;
use ui::action_menu::context_menu_icons::{FavoriteIcon, MarkAsReadIcon};
use ui::action_menu::{MenuGroup, MenuItem, SubMenu};
use ui::commands::toast_commands;
use view::prelude::*;

#[component]
pub fn MarkDMAsReadMenuItem(channel_id: Id, on_close: Callback) -> Node {
    let icon = jsx! { <MarkAsReadIcon data-flx="ui.action-menu.items.channel-menu-items.mark-channel-as-read-menu-item.mark-as-read-icon" /> };
    let mark = move || {
        read_state_commands::ack(channel_id, true, true);
        on_close.run();
    };
    jsx! { <MenuItem icon={icon} onClick={mark} disabled={!read_states().has_unread(channel_id)}>{tr!("Mark as read")}</MenuItem> }
}

#[component]
pub fn FavoriteDMMenuItem(channel_id: Id, on_close: Callback) -> Node {
    if !accessibility().show_favorites() {
        return Node::Empty;
    }
    if favorites().get_channel(channel_id).is_some() {
        let icon = jsx! { <FavoriteIcon filled={true} data-flx="ui.action-menu.items.channel-menu-items.favorite-channel-menu-item.favorite-icon" /> };
        let remove = move || {
            favorites().remove_channel(channel_id);
            toast_commands::brief_success(tr!("Channel removed from favourites"));
            on_close.run();
        };
        return jsx! { <MenuItem icon={icon} onClick={remove}>{tr!("Unfavourite DM")}</MenuItem> };
    }
    let add = Callback::new(move |category: Option<Str>| {
        favorites().add_channel(channel_id, Id::ME, category);
        toast_commands::brief_success(tr!("Channel added to favourites"));
        on_close.run();
    });
    let categories = favorites().sorted_categories();
    if categories.is_empty() {
        let icon = jsx! { <FavoriteIcon data-flx="ui.action-menu.items.channel-menu-items.favorite-channel-menu-item.favorite-icon--2" /> };
        return jsx! { <MenuItem icon={icon} onClick={move || add.call(None)}>{tr!("Favourite DM")}</MenuItem> };
    }
    let list = move |()| {
        let items = categories.iter().map(|category| {
            let id = category.id.clone();
            jsx! { <MenuItem key={&category.id} onClick={with!((add) move || add.call(Some(id.clone())))}>{&category.name}</MenuItem> }
        });
        jsx! {
            <MenuGroup>
                <MenuItem onClick={with!((add) move || add.call(None))}>{tr!("Uncategorised")}</MenuItem>
                {items.collect::<Vec<_>>()}
            </MenuGroup>
        }
    };
    jsx! { <SubMenu label={tr!("Favourite DM")} render={list} /> }
}
