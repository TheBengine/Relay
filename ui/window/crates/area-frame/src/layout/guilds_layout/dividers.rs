// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (GuildListDivider, BottomDropZone)

use super::rows::{GuildDragItem, GuildDropPosition, GuildDropResult, OnGuildDrop};
use crate::awaiting::rail::use_guild_drop;
use css::GuildsLayout as styles;
use view::prelude::*;

#[component]
pub fn GuildListDivider(next_row_extended: bool) -> Node {
    let data_flx = if next_row_extended {
        "app.guilds-layout.guild-list-divider.guild-divider-slot"
    } else {
        "app.guilds-layout.guild-list-divider.guild-divider-slot--2"
    };
    jsx! {
        <flx-app-guild-list-divider-slot className={cx!["flx-element", styles::guildDividerSlot]}
            data-next-row-extended={next_row_extended.then_some("true")} data-flx={data_flx}>
            <flx-app-guild-list-divider className={cx!["flx-element", styles::guildDivider]}
                data-flx="app.guilds-layout.guild-list-divider.guild-divider" />
        </flx-app-guild-list-divider-slot>
    }
}

/// Below the last community while something is dragged: there it goes to the end.
#[component]
pub fn BottomDropZone(on_guild_drop: OnGuildDrop, last_item_key: Str, last_item_is_folder: bool) -> Node {
    let last = last_item_key.clone();
    let drop = use_guild_drop(
        move |item| item.id != last,
        move |item: GuildDragItem| {
            let result = GuildDropResult {
                target_id: last_item_key.clone(),
                position: GuildDropPosition::After,
                target_is_folder: last_item_is_folder,
                target_folder_id: None,
            };
            on_guild_drop.call((item, result));
        },
    );
    jsx! {
        <flx-app-guild-list-bottom-drop-zone ref={drop.drop_ref}
            className={cx![
                "flx-element", styles::guildListDropZone, styles::guildListDropZoneBottom, styles::guildListDropZoneEnabled,
                (drop.is_over && drop.can_drop, styles::guildListDropZoneActive),
            ]}
            data-flx="app.guilds-layout.bottom-drop-zone.guild-list-drop-zone" />
    }
}
