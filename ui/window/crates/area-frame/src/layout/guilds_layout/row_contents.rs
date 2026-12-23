// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (renderGuildNavigationRow)

use super::dividers::{BottomDropZone, GuildListDivider};
use super::guild_list_dm_animation::DMListAnimatedRow;
use super::navigation_rows::{
    contains_selected_guild, is_selected_channel, is_selected_guild, organized_item_key, RowKind,
};
use super::rows::{self, FolderItem, GuildItem, OnGuildDrop};
use super::scroll_targets::{dm_target, guild_target};
use crate::awaiting::rail::OrganizedItem;
use base::{tr, Id};
use css::GuildsLayout as styles;
use icons::ExclamationMarkIcon;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::Shared;
use ui::unread_indicators::FloatingUnreadTargetRegistry;
use ui_base::tooltip::{Tooltip, TooltipKind, TooltipMaxWidth, TooltipPosition, TooltipSize};
use view::prelude::*;

/// What the rows need of the rail around them.
pub struct RowContents {
    pub pathname: String,
    pub is_dragging: bool,
    pub organized_items: Shared<OrganizedItem>,
    pub should_render_guild_list_items: bool,
    pub visible_unavailable_count: usize,
    pub guild_navigation_indexes: Rc<FxHashMap<Id, usize>>,
    pub selected_guild_index: Option<usize>,
    pub registry: FloatingUnreadTargetRegistry,
    pub register_scroll_target: Callback<Str, rows::ScrollTargetRef>,
    pub on_guild_drop: OnGuildDrop,
    pub on_dm_hover_start: Callback<Id>,
    pub on_dm_hover_end: Callback<Id>,
    pub on_dm_removal_animation_complete: Callback<Id>,
}

fn item_slot(data_flx: &'static str, children: Node) -> Node {
    jsx! {
        <flx-app-guild-list-item-slot className={cx!["flx-element", styles::guildListItemSlot]} data-flx={data_flx}>
            {children}
        </flx-app-guild-list-item-slot>
    }
}

impl RowContents {
    pub fn render(&self, kind: &RowKind) -> Node {
        match kind {
            RowKind::Fluxer => rows::fluxer_button(),
            RowKind::Favorites => rows::favorites_button(),
            RowKind::Dm { row, is_last } => {
                let id = row.channel.id;
                jsx! {
                    <DMListAnimatedRow
                        channel={row.channel.clone()}
                        isLast={*is_last}
                        isSelected={is_selected_channel(&self.pathname, id)}
                        pendingRemoval={row.pending_removal}
                        reducedMotion={accessibility().use_reduced_motion()}
                        paused={self.is_dragging}
                        onHoverStart={self.on_dm_hover_start.clone()}
                        onHoverEnd={self.on_dm_hover_end.clone()}
                        onRemovalAnimationComplete={self.on_dm_removal_animation_complete.clone()}
                        scrollTargetRef={self.registry.register(dm_target(id))}
                        voiceCallActive={row.voice_call_active}
                    />
                }
            }
            RowKind::Divider => jsx! { <GuildListDivider nextRowExtended={self.should_render_guild_list_items} /> },
            RowKind::VisitingDivider => jsx! { <GuildListDivider nextRowExtended={true} /> },
            RowKind::Outage => self.outage(),
            RowKind::OrganizedItem(item) => self.organized_item(item),
            RowKind::BottomDropZone => self.bottom_drop_zone(),
            RowKind::VisitingGuild(guild) => item_slot(
                "app.guilds-layout.render-guild-navigation-row.visiting-guild-slot",
                rows::guild_list_item(GuildItem {
                    is_sorting_list: false,
                    guild: guild.clone(),
                    is_selected: is_selected_guild(&self.pathname, guild.id),
                    guild_index: None,
                    selected_guild_index: self.selected_guild_index,
                    on_guild_drop: None,
                    scroll_target_ref: self.registry.register(guild_target(guild.id)),
                }),
            ),
            RowKind::AddGuild => rows::add_guild_button(),
            RowKind::Help => rows::help_button(),
        }
    }

    fn organized_item(&self, item: &OrganizedItem) -> Node {
        let is_selected = contains_selected_guild(item, &self.pathname);
        match item {
            OrganizedItem::Folder { folder, guilds } => item_slot(
                "app.guilds-layout.render-guild-navigation-row.guild-list-item-slot--2",
                rows::guild_folder_item(FolderItem {
                    folder: folder.clone().into(),
                    guilds: guilds.clone(),
                    is_selected,
                    is_sorting_list: self.is_dragging,
                    on_guild_drop: self.on_guild_drop.clone(),
                    guild_navigation_indexes: self.guild_navigation_indexes.clone(),
                    selected_guild_index: self.selected_guild_index,
                    register_scroll_target: self.register_scroll_target.clone(),
                }),
            ),
            OrganizedItem::Guild(guild) => item_slot(
                "app.guilds-layout.render-guild-navigation-row.guild-list-item-slot--3",
                rows::guild_list_item(GuildItem {
                    is_sorting_list: self.is_dragging,
                    guild: guild.clone(),
                    is_selected,
                    guild_index: self.guild_navigation_indexes.get(&guild.id).copied(),
                    selected_guild_index: self.selected_guild_index,
                    on_guild_drop: Some(self.on_guild_drop.clone()),
                    scroll_target_ref: self.registry.register(guild_target(guild.id)),
                }),
            ),
        }
    }

    fn outage(&self) -> Node {
        let text = tr!(
            "{count, plural, one {# community is temporarily unavailable due to a flux capacitor malfunction.} other {# communities are temporarily unavailable due to a flux capacitor malfunction.}}",
            count = self.visible_unavailable_count
        );
        item_slot(
            "app.guilds-layout.render-guild-navigation-row.guild-list-item-slot",
            jsx! {
                <Tooltip position={TooltipPosition::Right} kind={TooltipKind::Error} maxWidth={TooltipMaxWidth::Xl} size={TooltipSize::Large} text={text}>
                    <flx-app-guild-list-unavailable className={cx!["flx-element", styles::unavailableContainer]}
                        data-flx="app.guilds-layout.render-guild-navigation-row.unavailable-container">
                        <flx-app-guild-list-unavailable-badge className={cx!["flx-element", styles::unavailableBadge]}
                            data-flx="app.guilds-layout.render-guild-navigation-row.unavailable-badge">
                            <ExclamationMarkIcon className={styles::unavailableIcon}
                                data-flx="app.guilds-layout.render-guild-navigation-row.unavailable-icon" />
                        </flx-app-guild-list-unavailable-badge>
                    </flx-app-guild-list-unavailable>
                </Tooltip>
            },
        )
    }

    fn bottom_drop_zone(&self) -> Node {
        let Some(last) = self.organized_items.last() else { return Node::Empty };
        jsx! {
            <flx-app-guild-list-drop-zone className={cx!["flx-element", styles::guildListDropZoneSlot]}
                data-flx="app.guilds-layout.render-guild-navigation-row.flx-app-guild-list-drop-zone">
                <BottomDropZone onGuildDrop={self.on_guild_drop.clone()} lastItemKey={organized_item_key(last)}
                    lastItemIsFolder={matches!(last, OrganizedItem::Folder { .. })} />
            </flx-app-guild-list-drop-zone>
        }
    }
}
