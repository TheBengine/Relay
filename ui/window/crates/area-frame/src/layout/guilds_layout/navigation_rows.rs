// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (the rows of the rail)

use super::guild_list_dm_animation::DMListRow;
use crate::awaiting::rail::{self, OrganizedItem};
use crate::hooks::navigation_list::{FocusTargetIdentity, NavigationRow};
use base::Id;
use rustc_hash::FxHashMap;
use state::Guild;
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::Shared;
use view::prelude::*;

/// What stands in a row. The source's `discovery` and `download` never show in Relay.
#[derive(Clone)]
pub enum RowKind {
    Fluxer,
    Favorites,
    Dm { row: DMListRow, is_last: bool },
    Divider,
    Outage,
    OrganizedItem(OrganizedItem),
    BottomDropZone,
    VisitingDivider,
    VisitingGuild(Rc<Guild>),
    AddGuild,
    /// The last row of the real window: there, with a gap below it, and empty.
    Help,
}

#[derive(Clone)]
pub struct GuildNavigationRow {
    pub nav: NavigationRow,
    pub kind: RowKind,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GuildNavigationVisibility {
    pub favorites_visible: bool,
    pub add_guild_visible: bool,
    pub help_visible: bool,
}

pub fn guild_navigation_visibility() -> GuildNavigationVisibility {
    GuildNavigationVisibility {
        favorites_visible: accessibility().show_favorites(),
        add_guild_visible: !rail::single_community_enabled(),
        help_visible: !rail::help_button_hidden(),
    }
}

pub struct GuildNavigationRowsRequest<'a> {
    pub has_unavailable_guilds: bool,
    pub is_dragging: bool,
    pub organized_items: &'a Shared<OrganizedItem>,
    pub should_render_guild_list_items: bool,
    pub visible_dm_list_rows: &'a Shared<DMListRow>,
    pub visibility: GuildNavigationVisibility,
    pub visiting_guilds: &'a [Rc<Guild>],
}

pub fn organized_item_key(item: &OrganizedItem) -> Str {
    match item {
        OrganizedItem::Folder { folder, .. } => folder_key(folder.id.value().copied()),
        OrganizedItem::Guild(guild) => guild.id.to_string().into(),
    }
}

/// `folder-${id}`
pub fn folder_key(id: Option<i64>) -> Str {
    id.map_or(Str::from("folder-null"), |id| format!("folder-{id}").into())
}

pub fn dm_row_key(channel: Id) -> Str {
    format!("dm:{channel}").into()
}

pub fn organized_row_key(item: &OrganizedItem) -> Str {
    format!("organized:{}", organized_item_key(item)).into()
}

fn named(key: &'static str, focusable: bool, kind: RowKind) -> GuildNavigationRow {
    let focus_target_identity = FocusTargetIdentity::Name(key);
    GuildNavigationRow { nav: NavigationRow { key: key.into(), focusable, focus_target_identity }, kind }
}

fn focusable(key: Str, focus_target_identity: FocusTargetIdentity, kind: RowKind) -> GuildNavigationRow {
    GuildNavigationRow { nav: NavigationRow { key, focusable: true, focus_target_identity }, kind }
}

pub fn create_guild_navigation_rows(request: GuildNavigationRowsRequest) -> Vec<GuildNavigationRow> {
    let GuildNavigationRowsRequest { organized_items, visible_dm_list_rows, visibility, visiting_guilds, .. } = request;
    let mut rows = vec![named("fluxer", true, RowKind::Fluxer)];
    if visibility.favorites_visible {
        rows.push(named("favorites", true, RowKind::Favorites));
    }
    let dm_rows = visible_dm_list_rows.identity();
    rows.extend(visible_dm_list_rows.iter().enumerate().map(|(index, row)| {
        let kind = RowKind::Dm { row: row.clone(), is_last: index + 1 == visible_dm_list_rows.len() };
        focusable(dm_row_key(row.channel.id), FocusTargetIdentity::Object(dm_rows.clone(), index), kind)
    }));
    rows.push(named("divider", false, RowKind::Divider));
    if request.should_render_guild_list_items {
        if request.has_unavailable_guilds {
            rows.push(named("outage", false, RowKind::Outage));
        }
        let items = organized_items.identity();
        rows.extend(organized_items.iter().enumerate().map(|(index, item)| {
            let identity = FocusTargetIdentity::Object(items.clone(), index);
            focusable(organized_row_key(item), identity, RowKind::OrganizedItem(item.clone()))
        }));
        if request.is_dragging && !organized_items.is_empty() {
            rows.push(named("bottom-drop-zone", false, RowKind::BottomDropZone));
        }
    }
    if !visiting_guilds.is_empty() {
        rows.push(named("visiting-divider", false, RowKind::VisitingDivider));
        rows.extend(visiting_guilds.iter().map(|guild| {
            let key = format!("visiting:{}", guild.id).into();
            focusable(key, FocusTargetIdentity::Object(guild.clone(), 0), RowKind::VisitingGuild(guild.clone()))
        }));
    }
    if visibility.add_guild_visible {
        rows.push(named("add-guild", true, RowKind::AddGuild));
    }
    if visibility.help_visible {
        rows.push(named("help", true, RowKind::Help));
    }
    rows
}

pub fn has_gap_after(row: &RowKind, next: Option<&RowKind>) -> bool {
    match row {
        RowKind::Fluxer | RowKind::AddGuild | RowKind::Help => true,
        RowKind::Favorites => matches!(next, Some(RowKind::Dm { .. })),
        RowKind::OrganizedItem(_) => !matches!(next, Some(RowKind::OrganizedItem(_))),
        RowKind::VisitingGuild(_) => !matches!(next, Some(RowKind::VisitingGuild(_))),
        _ => false,
    }
}

pub fn is_selected_channel(pathname: &str, channel: Id) -> bool {
    pathname.starts_with(&format!("/channels/@me/{channel}"))
}

pub fn is_selected_guild(pathname: &str, guild: Id) -> bool {
    pathname.starts_with(&format!("/channels/{guild}"))
}

pub fn contains_selected_guild(item: &OrganizedItem, pathname: &str) -> bool {
    match item {
        OrganizedItem::Folder { guilds, .. } => guilds.iter().any(|guild| is_selected_guild(pathname, guild.id)),
        OrganizedItem::Guild(guild) => is_selected_guild(pathname, guild.id),
    }
}

/// The row that stands for the page that is open.
pub fn selected_guild_navigation_key(
    pathname: &str,
    organized_items: &[OrganizedItem],
    visible_dm_list_rows: &[DMListRow],
    visibility: GuildNavigationVisibility,
) -> Option<Str> {
    if let Some(row) = visible_dm_list_rows.iter().find(|row| is_selected_channel(pathname, row.channel.id)) {
        return Some(dm_row_key(row.channel.id));
    }
    if let Some(item) = organized_items.iter().find(|item| contains_selected_guild(item, pathname)) {
        return Some(organized_row_key(item));
    }
    match pathname {
        "/channels/@favorites" if visibility.favorites_visible => Some("favorites".into()),
        "/channels/@me" => Some("fluxer".into()),
        _ => None,
    }
}

/// Each community's place counted through all folders.
pub fn guild_navigation_indexes(organized_items: &[OrganizedItem]) -> FxHashMap<Id, usize> {
    let ids = organized_items.iter().flat_map(|item| match item {
        OrganizedItem::Folder { guilds, .. } => guilds.iter().map(|guild| guild.id).collect(),
        OrganizedItem::Guild(guild) => vec![guild.id],
    });
    ids.enumerate().map(|(index, id)| (id, index)).collect()
}

pub fn selected_guild_navigation_index(pathname: &str, indexes: &FxHashMap<Id, usize>) -> Option<usize> {
    indexes.iter().filter(|(id, _)| is_selected_guild(pathname, **id)).map(|(_, index)| *index).min()
}

#[cfg(test)]
#[path = "navigation_rows_tests.rs"]
pub(super) mod tests;
