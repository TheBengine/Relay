// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx: `createGuildRailItemProjection`
// and components/skeleton/ShellHint.ts: `encodeRailItem`

//! The bar with the communities, for the grey window.

use super::measure::all;
use crate::awaiting::{rail, rail_items};
use crate::layout::guilds_layout::navigation_rows::{contains_selected_guild, guild_navigation_visibility, is_selected_guild};
use base::constants::user_constants::{guild_folder_flags::SHOW_ICON_WHEN_COLLAPSED, UNCATEGORIZED_FOLDER_ID};
use base::Id;
use serde_json::{json, Value};
use state::guild::guild_list::OrganizedItem;
use view::prelude::*;

/// As many rows as the grey window draws.
const MAX_ROWS: usize = 24;
const MAX_INLINE_DMS: usize = 16;
const MAX_FOLDER_PREVIEWS: usize = 4;
const GUILD: i32 = 0;
const COLLAPSED_FOLDER: i32 = 1;
const EXPANDED_FOLDER: i32 = 2;
const ADD_GUILD: u32 = 2;
const HELP: u32 = 8;

/// Nothing, something unread, somebody was mentioned.
fn indicator(guild: Id) -> i32 {
    match () {
        () if rail_items::mention_count_for_guild(guild) > 0 => 2,
        () if rail_items::guild_is_unread(guild) => 1,
        () => 0,
    }
}

fn item(item: &OrganizedItem, pathname: &str) -> Vec<i32> {
    match item {
        OrganizedItem::Guild(guild) => vec![GUILD, indicator(guild.id)],
        OrganizedItem::Folder { folder, guilds } => {
            let indicators: Vec<i32> = guilds.iter().map(|guild| indicator(guild.id)).take(MAX_ROWS - 1).collect();
            let strongest = indicators.iter().copied().max().unwrap_or(0);
            if !rail_items::is_folder_expanded(folder.id.unwrap_or(UNCATEGORIZED_FOLDER_ID)) {
                let shows_icon = folder.flags & SHOW_ICON_WHEN_COLLAPSED != 0;
                return vec![COLLAPSED_FOLDER, strongest, guilds.len().min(MAX_FOLDER_PREVIEWS) as i32, i32::from(shows_icon)];
            }
            let selected = guilds.iter().position(|guild| is_selected_guild(pathname, guild.id));
            let start = [EXPANDED_FOLDER, strongest, indicators.len() as i32, selected.map_or(-1, |at| at as i32)];
            start.into_iter().chain(indicators).collect()
        }
    }
}

pub fn add(hint: &mut Value, pathname: &str) {
    let document = dom::document();
    let visibility = guild_navigation_visibility();
    let items = rail::organized_guild_list();
    let dms = all(&document, "app.guild-list-dm-animation.dm-list-item").into_iter().take(MAX_INLINE_DMS).count();
    let is_favorites = pathname.starts_with("/channels/@favorites");
    let selected_top = match () {
        () if pathname == "/channels/@me" || pathname == "/" => 0,
        () if is_favorites && visibility.favorites_visible => 1,
        () => -1,
    };
    let bottom = if visibility.add_guild_visible { ADD_GUILD } else { 0 } | if visibility.help_visible { HELP } else { 0 };
    let scroll_top = ui_base::state::dimension::dimension().guild_list_scroll_top();
    let values = json!({
        "rf": 1,
        "rv": u32::from(visibility.favorites_visible),
        "ru": vec![1; dms],
        "rti": selected_top,
        "ro": u32::from(rail::total_unavailable_guilds() > 0),
        "ri": items.iter().take(MAX_ROWS).map(|entry| item(entry, pathname)).collect::<Vec<_>>(),
        "rgi": items.iter().position(|entry| contains_selected_guild(entry, pathname)).map_or(-1, |at| at as i32),
        "rbm": bottom,
        "rbi": -1,
        "rs": scroll_top.round().clamp(0.0, 100_000.0) as u32,
    });
    if let (Some(hint), Value::Object(values)) = (hint.as_object_mut(), values) {
        hint.extend(values);
    }
}
