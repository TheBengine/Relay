// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItem.tsx

use super::guild_list_item_props::{GuildListItemProps as Props, OnGuildDrop, ScrollTargetRef};
use super::guild_list_item_variants::DesktopGuildListItem;
use state::Guild;
use std::rc::Rc;
use view::prelude::*;

/// A community in the rail.
#[component]
pub fn GuildListItem(
    guild: Rc<Guild>,
    is_sorting_list: bool,
    is_selected: bool,
    guild_index: Option<usize>,
    selected_guild_index: Option<usize>,
    on_guild_drop: OnGuildDrop,
    disable_drag: bool,
    inside_folder_id: Option<i64>,
    is_last_inside_folder: bool,
    scroll_target_ref: ScrollTargetRef,
) -> Node {
    let item = Props {
        guild,
        is_sorting_list,
        is_selected,
        guild_index,
        selected_guild_index,
        on_guild_drop,
        disable_drag,
        inside_folder_id,
        is_last_inside_folder,
        scroll_target_ref,
    };
    jsx! { <DesktopGuildListItem item={item} /> }
}
