// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItemVariants.tsx, only `DesktopGuildListItem`.

use super::guild_list_item_content::GuildListItemContent;
use super::guild_list_item_props::GuildListItemProps;
use super::use_guild_list_item_drag_and_drop::use_guild_list_item_drag_and_drop;
use view::prelude::*;

#[component]
pub fn DesktopGuildListItem(item: GuildListItemProps) -> Node {
    let item_ref = use_ref(|| None::<HtmlElement>);
    let drag_and_drop = use_guild_list_item_drag_and_drop(&item, item_ref);
    jsx! { <GuildListItemContent item={item} itemRef={item_ref} dragAndDrop={drag_and_drop} /> }
}
