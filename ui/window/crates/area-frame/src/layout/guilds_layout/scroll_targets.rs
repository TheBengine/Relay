// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (what the floating "New" points at)

use super::guild_list_dm_animation::DMListRow;
use super::navigation_rows::{dm_row_key, folder_key, organized_row_key};
use crate::awaiting::rail_items::is_folder_expanded;
use crate::awaiting::rail::{self, GuildFolder, OrganizedItem};
use crate::hooks::navigation_list::{bounds_within, NavigationRowBounds};
use base::constants::user_constants::UNCATEGORIZED_FOLDER_ID;
use base::Id;
use rustc_hash::FxHashMap;
use state::Guild;
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::Shared;
use ui::scroller::ScrollerHandle;
use ui::unread_indicators::{
    FloatingUnreadIndicators, FloatingUnreadTarget, FloatingUnreadTargetRegistry, ScrollIndicatorSeverity, VerticalEdge,
};
use view::prelude::*;

const ESTIMATED_GUILD_ROW_HEIGHT: f64 = 54.0;
pub const GUILD_LIST_SCROLLER_IDENTITY: &str = "guild-list-scroller";

pub type TargetBounds = FxHashMap<Str, NavigationRowBounds>;

pub fn dm_target(channel: Id) -> Str {
    format!("dm-{channel}").into()
}

pub fn guild_target(guild: Id) -> Str {
    format!("guild-{guild}").into()
}

fn is_expanded(folder: &GuildFolder) -> bool {
    is_folder_expanded(folder.id.or(UNCATEGORIZED_FOLDER_ID))
}

/// The row a target is in.
#[derive(Clone, PartialEq, Debug)]
pub struct GuildListTargetRow {
    pub row_key: Str,
    /// Its place in an open folder, the folder itself being 0.
    pub nested_index: Option<usize>,
}

pub fn create_guild_target_rows(
    organized_items: &[OrganizedItem],
    visible_dm_list_rows: &[DMListRow],
) -> FxHashMap<Str, GuildListTargetRow> {
    let mut rows = FxHashMap::default();
    for row in visible_dm_list_rows {
        let id = row.channel.id;
        rows.insert(dm_target(id), GuildListTargetRow { row_key: dm_row_key(id), nested_index: None });
    }
    for item in organized_items {
        let row_key = organized_row_key(item);
        match item {
            OrganizedItem::Folder { folder, guilds } if is_expanded(folder) => {
                for (index, guild) in guilds.iter().enumerate() {
                    let row = GuildListTargetRow { row_key: row_key.clone(), nested_index: Some(index + 1) };
                    rows.insert(guild_target(guild.id), row);
                }
            }
            OrganizedItem::Folder { folder, .. } => {
                rows.insert(folder_key(folder.id.value().copied()), GuildListTargetRow { row_key, nested_index: None });
            }
            OrganizedItem::Guild(guild) => {
                rows.insert(guild_target(guild.id), GuildListTargetRow { row_key, nested_index: None });
            }
        }
    }
    rows
}

fn estimated_bounds(row: NavigationRowBounds, nested_index: Option<usize>) -> NavigationRowBounds {
    let Some(nested_index) = nested_index else { return row };
    let top = row.bottom.min(row.top + nested_index as f64 * ESTIMATED_GUILD_ROW_HEIGHT);
    NavigationRowBounds { top, bottom: row.bottom.min(top + ESTIMATED_GUILD_ROW_HEIGHT) }
}

pub fn resolve_guild_target_bounds(
    targets: &[FloatingUnreadTarget],
    target_rows: &FxHashMap<Str, GuildListTargetRow>,
    registry: FloatingUnreadTargetRegistry,
    scroll_node: Option<HtmlElement>,
    get_row_bounds: &Callback<Vec<Str>, TargetBounds>,
) -> TargetBounds {
    let mut bounds = TargetBounds::default();
    let Some(scroll_node) = scroll_node else { return bounds };
    let mut unmounted = Vec::new();
    for target in targets {
        let node = registry.get_target_node(&target.id);
        if let Some(measured) = node.and_then(|node| bounds_within(&scroll_node, &node)) {
            bounds.insert(target.id.clone(), measured);
        } else if let Some(row) = target_rows.get(&target.id) {
            unmounted.push((target.id.clone(), row));
        }
    }
    if unmounted.is_empty() {
        return bounds;
    }
    let row_bounds = get_row_bounds.call(unmounted.iter().map(|(_, row)| row.row_key.clone()).collect());
    for (id, row) in unmounted {
        if let Some(known) = row_bounds.get(&row.row_key) {
            bounds.insert(id, estimated_bounds(*known, row.nested_index));
        }
    }
    bounds
}

fn dm_severity(channel: Id) -> Option<ScrollIndicatorSeverity> {
    if rail::private_channel_mention_count(channel) > 0 {
        return Some(ScrollIndicatorSeverity::Mention);
    }
    // `getChannelUnreadState(...).shouldShowUnreadIndicator`
    let shows = rail::has_unread_private_channel(channel)
        && (!rail::is_private_channel_muted(channel) || accessibility().show_faded_unread_on_muted_channels());
    shows.then_some(ScrollIndicatorSeverity::Unread)
}

fn guild_severity(guild: Id) -> Option<ScrollIndicatorSeverity> {
    if rail::mention_count_for_guild(guild) > 0 {
        return Some(ScrollIndicatorSeverity::Mention);
    }
    rail::guild_is_unread(guild).then_some(ScrollIndicatorSeverity::Unread)
}

fn folder_severity(guilds: &[Rc<Guild>]) -> Option<ScrollIndicatorSeverity> {
    let severities: Vec<_> = guilds.iter().filter_map(|guild| guild_severity(guild.id)).collect();
    severities.iter().copied().find(|severity| *severity == ScrollIndicatorSeverity::Mention).or(severities.first().copied())
}

fn scroll_indicator_targets(dm_list_rows: &[DMListRow], organized_items: &[OrganizedItem]) -> Vec<FloatingUnreadTarget> {
    let mut targets = Vec::new();
    let mut push = |id: Str, severity: Option<ScrollIndicatorSeverity>| {
        targets.extend(severity.map(|severity| FloatingUnreadTarget { id, severity }));
    };
    for row in dm_list_rows {
        push(dm_target(row.channel.id), dm_severity(row.channel.id));
    }
    for item in organized_items {
        match item {
            OrganizedItem::Folder { folder, guilds } if is_expanded(folder) => {
                guilds.iter().for_each(|guild| push(guild_target(guild.id), guild_severity(guild.id)));
            }
            OrganizedItem::Folder { folder, guilds } => push(folder_key(folder.id.value().copied()), folder_severity(guilds)),
            OrganizedItem::Guild(guild) => push(guild_target(guild.id), guild_severity(guild.id)),
        }
    }
    targets
}

/// A component of its own, so that what is read does not draw the whole rail anew.
#[component]
pub fn GuildScrollIndicators(
    dm_list_rows: Shared<DMListRow>,
    organized_items: Shared<OrganizedItem>,
    get_target_bounds: Callback<Vec<FloatingUnreadTarget>, TargetBounds>,
    get_target_node: Callback<Str, Option<HtmlElement>>,
    label: Str,
    measurement_revision: u64,
    scroll_to_target: Callback<(Str, VerticalEdge), bool>,
    scroller: ScrollerHandle,
) -> Node {
    let targets = scroll_indicator_targets(&dm_list_rows, &organized_items);
    let stable = use_ref(|| Shared::<FloatingUnreadTarget>::default());
    if stable.with(|stable| stable[..] != targets[..]) {
        stable.set(targets.into());
    }
    jsx! {
        <FloatingUnreadIndicators
            label={label}
            scroller={scroller}
            scrollerIdentity={GUILD_LIST_SCROLLER_IDENTITY}
            targets={stable.get()}
            getTargetNode={get_target_node}
            getTargetBounds={get_target_bounds}
            scrollToTarget={scroll_to_target}
            measurementRevision={measurement_revision}
        />
    }
}
