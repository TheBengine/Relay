// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildFolderItem.tsx

use super::guild_folder_item_parts::*;
use super::guild_list_indicator::resolve_guild_list_indicator_bar_target;
use super::guild_list_item::GuildListItem;
use super::guild_list_item_props::{OnGuildDrop, ScrollTargetRef};
use super::use_guild_list_item_drag_and_drop::use_rail_drag_and_drop;
use super::use_guild_list_item_state::mention_count_aria;
use super::voice_badge::VoiceBadge;
use crate::awaiting::rail_items::{
    guild_folder_context_menu, guild_is_unread, is_folder_expanded, is_keyboard_activation_key, is_light_theme,
    mention_count_for_guild, open_context_menu_from_event, toggle_folder_expanded, use_hover, AnimeFlx,
    MentionBadgeAnimated, FLX,
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use crate::layout::dnd::dnd_types::{DragItemType, GuildDragItem};
use crate::layout::dnd::guild_reorder_state_machine::{GuildReorderIndicator, GuildReorderTarget};
use base::constants::user_constants::{guild_folder_flags, UNCATEGORIZED_FOLDER_ID};
use base::wire::GuildFolder;
use base::{tr, Id};
use css::{GuildFolderItem as styles, GuildsLayout as guild_styles};
use router::use_location;
use rustc_hash::FxHashMap;
use state::Guild;
use std::rc::Rc;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::motion::{self, AnimatePresence, Initial, Transition};
use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

fn yes(is: bool) -> Option<&'static str> {
    is.then_some("true")
}

/// Several communities in one place of the rail.
#[component]
pub fn GuildFolderItem(
    folder: Rc<GuildFolder>,
    guilds: Vec<Rc<Guild>>,
    is_selected: bool,
    is_sorting_list: bool,
    on_guild_drop: OnGuildDrop,
    guild_navigation_indexes: Rc<FxHashMap<Id, usize>>,
    selected_guild_index: Option<usize>,
    register_scroll_target: Option<Callback<Str, Callback<Option<web::Element>>>>,
) -> Node {
    let location = use_location();
    let own_id = folder.id.value().copied();
    let expansion_id = own_id.unwrap_or(UNCATEGORIZED_FOLDER_ID);
    let is_expanded = is_folder_expanded(expansion_id);
    let (hover_ref, is_hovering) = use_hover();
    let focusable_ref = use_ref(|| None::<HtmlElement>);
    let focus_ring_target_ref = use_ref(|| None::<HtmlElement>);
    let item_ref = use_ref(|| None::<HtmlElement>);
    let context_menu_open = use_context_menu_hover_state(item_ref, true);
    let folder_name: Str = folder
        .name
        .value()
        .filter(|name| !name.is_empty())
        .cloned()
        .or_else(|| Some(derive_guild_folder_name(&guilds)).filter(|name| !name.is_empty()).map(Str::from))
        .unwrap_or_else(|| tr!("Folder"));
    let folder_color = get_folder_color(folder.color.value().copied(), is_light_theme());
    let folder_id: Str = own_id.map_or("folder-null".into(), |id| format!("folder-{id}").into());
    let has_unread_messages = guilds.iter().any(|guild| guild_is_unread(guild.id));
    let total_mention_count: u32 = guilds.iter().map(|guild| mention_count_for_guild(guild.id)).sum();
    let scroll_target = |id: Str| -> ScrollTargetRef { register_scroll_target.as_ref().map(|register| register.call(id)) };
    let folder_scroll_target_ref = scroll_target(folder_id.clone());
    let folder_activity = resolve_folder_voice_activity(&guilds);
    let mut parts = vec![
        tr!("{folderName} folder", folderName = &folder_name),
        if is_expanded { tr!("expanded") } else { tr!("collapsed") },
    ];
    if total_mention_count > 0 {
        parts.push(mention_count_aria(total_mention_count));
    } else if has_unread_messages {
        parts.push(tr!("unread"));
    }
    if folder_activity.is_some() {
        parts.push(tr!("voice activity"));
    }
    let folder_aria_label = parts.iter().map(|part| &**part).collect::<Vec<&str>>().join(", ");
    let drag_and_drop = use_rail_drag_and_drop(
        GuildDragItem { kind: DragItemType::GuildFolder, id: folder_id.clone(), is_folder: true, folder_id: own_id },
        GuildReorderTarget::Folder { id: folder_id },
        false,
        item_ref,
        on_guild_drop.clone(),
    );
    let drop_indicator = drag_and_drop.drop_indicator;
    let handle_toggle_expanded = move || toggle_folder_expanded(expansion_id);
    let handle_key_down = move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            handle_toggle_expanded();
        }
    };
    let handle_context_menu = with!((folder, guilds) move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let (folder, guilds) = (folder.clone(), guilds.clone());
        open_context_menu_from_event(&event, move |on_close| guild_folder_context_menu(&folder, &guilds, on_close));
    });
    let should_show_hover_state = is_hovering || context_menu_open;
    let show_folder_indicator = has_unread_messages || is_selected || should_show_hover_state;
    let indicator_target = resolve_guild_list_indicator_bar_target(is_selected, should_show_hover_state);
    let reduced = accessibility().use_reduced_motion();
    let tooltip_text = if is_expanded { tr!("Collapse {folderName}", folderName = &folder_name) } else { folder_name };
    let expand_transition = || match reduced {
        true => Transition::tween(0.0),
        false => Transition::tween(0.2).ease([0.25, 0.1, 0.25, 1.0]),
    };
    let faded = ui_base::target! { "opacity" => 0 };
    let raised = ui_base::target! { "opacity" => 0, "translateY" => "-0.5rem" };
    let folder_icon = |flx: &'static str| {
        jsx! {
            <flx-app-guild-folder-item-icon className={cx![FLX, styles::folderHeaderButton]} data-flx={flx}>
                {render_collapsed_folder_icon(&folder.icon.cloned().unwrap_or_default())}
            </flx-app-guild-folder-item-icon>
        }
    };

    let expanded_folder_background = is_expanded.then(|| jsx! {
        <AnimeFlx
            tag="flx-app-guild-folder-backdrop"
            className={styles::expandedFolderBackground}
            from={if reduced { Initial::AtRest } else { Initial::from(faded.clone()) }}
            to={ui_base::target! { "opacity" => 1 }}
            tween={expand_transition()}
            leave={(!reduced).then_some(faded)}
            data-flx="app.sidebar-nav.guild-folder-item.render-expanded-folder-background.expanded-folder-background"
        />
    });
    let collapsed_folder_indicator = (!is_expanded && !is_sorting_list && show_folder_indicator).then(|| jsx! {
        <flx-app-guild-folder-indicator
            className={cx![FLX, guild_styles::guildIndicator]}
            data-flx="app.sidebar-nav.guild-folder-item.render-collapsed-folder-indicator.flx-app-guild-folder-indicator"
        >
            <motion::Span
                className={guild_styles::guildIndicatorBar}
                initial={false}
                animate={indicator_target}
                exit={ui_base::target! { "opacity" => if reduced { 1 } else { 0 } }}
                transition={Transition::tween(if reduced { 0.0 } else { 0.2 }).ease([0.25, 0.1, 0.25, 1.0])}
                data-flx="app.sidebar-nav.guild-folder-item.render-collapsed-folder-indicator.anime-span"
            />
        </flx-app-guild-folder-indicator>
    });
    let collapsed_folder = || {
        let show_icon = guild_folder_flags::SHOW_ICON_WHEN_COLLAPSED;
        let folder_visual = if folder.flags.or(0) & show_icon == show_icon {
            folder_icon("app.sidebar-nav.guild-folder-item.render-collapsed-folder.folder-header-button")
        } else {
            let first_four = guilds.iter().take(4).map(|guild| jsx! { <MiniGuildIcon key={guild.id} guild={guild} /> });
            jsx! {
                <flx-app-guild-folder-item-grid
                    className={cx![FLX, styles::collapsedFolder]}
                    data-flx="app.sidebar-nav.guild-folder-item.render-collapsed-folder.collapsed-folder"
                >
                    {first_four.collect::<Vec<_>>()}
                </flx-app-guild-folder-item-grid>
            }
        };
        jsx! {
            <>
                <flx-app-guild-folder-item-backdrop
                    className={cx![FLX, styles::collapsedFolderBackground]}
                    data-flx="app.sidebar-nav.guild-folder-item.render-collapsed-folder.collapsed-folder-background"
                />
                {folder_visual}
                {folder_activity.map(|activity| jsx! { <VoiceBadge activity={activity} /> })}
                <flx-app-guild-folder-item-badge
                    aria-hidden="true"
                    className={cx![FLX, styles::folderBadge, (total_mention_count > 0, styles::folderBadgeActive)]}
                    data-flx="app.sidebar-nav.guild-folder-item.render-collapsed-folder.folder-badge"
                >
                    <MentionBadgeAnimated mentionCount={total_mention_count} size="small" />
                </flx-app-guild-folder-item-badge>
            </>
        }
    };
    let expanded_guild = |(index, guild): (usize, &Rc<Guild>)| {
        let guild_id = guild.id;
        jsx! {
            <GuildListItem
                key={guild_id}
                guild={guild}
                isSelected={location.pathname().starts_with(&format!("/channels/{guild_id}"))}
                guildIndex={guild_navigation_indexes.get(&guild_id).copied()}
                selectedGuildIndex={selected_guild_index}
                onGuildDrop={on_guild_drop.clone()}
                insideFolderId={own_id}
                isLastInsideFolder={index + 1 == guilds.len()}
                isSortingList={is_sorting_list}
                disableDrag={false}
                scrollTargetRef={scroll_target(format!("guild-{guild_id}").into())}
            />
        }
    };
    let expanded_guilds = is_expanded.then(|| jsx! {
        <AnimeFlx
            tag="flx-app-guild-folder-guilds"
            className={styles::expandedGuilds}
            from={if reduced { Initial::AtRest } else { Initial::from(raised.clone()) }}
            to={ui_base::target! { "opacity" => 1, "translateY" => "0rem" }}
            tween={expand_transition()}
            leave={(!reduced).then_some(raised)}
            data-flx="app.sidebar-nav.guild-folder-item.render-expanded-guilds.expanded-guilds"
        >
            {guilds.iter().enumerate().map(expanded_guild).collect::<Vec<_>>()}
        </AnimeFlx>
    });
    let tooltip = move |()| {
        jsx! {
            <flx-app-guild-folder-item-tooltip
                className={cx![FLX, styles::folderTooltipContainer]}
                data-flx="app.sidebar-nav.guild-folder-item.folder-tooltip-container"
            >
                <span className={styles::folderTooltipName} data-flx="app.sidebar-nav.guild-folder-item.folder-tooltip-name">
                    {&tooltip_text}
                </span>
            </flx-app-guild-folder-item-tooltip>
        }
    };
    jsx! {
        <flx-app-guild-folder-item
            className={cx![FLX, styles::folderContainer]}
            style={style! { "--folder-accent" => folder_color }}
            data-flx="app.sidebar-nav.guild-folder-item.folder-container"
            data-expanded={yes(is_expanded)}
            data-selected={yes(is_selected)}
            data-hovered={yes(should_show_hover_state)}
        >
            <AnimatePresence initial={false}>{expanded_folder_background}</AnimatePresence>
            <Tooltip position={TooltipPosition::Right} maxWidth={TooltipMaxWidth::Xl} size={TooltipSize::Large} text={LazyText::Make(Callback::new(tooltip))}>
                <FocusRing
                    focusTarget={focusable_ref}
                    ringTarget={focus_ring_target_ref}
                    offset={Offset::all(-2.0)}
                    data-flx="app.sidebar-nav.guild-folder-item.focus-ring"
                >
                    <flx-app-guild-folder-item-toggle
                        className={cx![
                            FLX,
                            styles::folderHeader,
                            (drop_indicator == Some(GuildReorderIndicator::Top), styles::dropIndicatorTop),
                            (drop_indicator == Some(GuildReorderIndicator::Bottom), styles::dropIndicatorBottom),
                            (drop_indicator == Some(GuildReorderIndicator::Inside), styles::dropIndicatorInside),
                        ]}
                        ref={drag_and_drop.drag_connector_ref}
                        ref={drag_and_drop.drop_connector_ref}
                        ref={hover_ref}
                        ref={focusable_ref}
                        ref={item_ref}
                        ref={folder_scroll_target_ref}
                        role="button"
                        tabIndex={0}
                        data-guild-list-focus-item="true"
                        aria-label={folder_aria_label}
                        aria-expanded={if is_expanded { "true" } else { "false" }}
                        onClick={handle_toggle_expanded}
                        onContextMenu={handle_context_menu}
                        onKeyDown={handle_key_down}
                        style={style! { "cursor" => drag_and_drop.is_dragging.then_some("grabbing") }}
                        data-flx="app.sidebar-nav.guild-folder-item.folder-header.toggle-expanded"
                    >
                        <AnimatePresence>{collapsed_folder_indicator}</AnimatePresence>
                        <flx-app-guild-folder-item-frame
                            className={cx![FLX, styles::relative]}
                            ref={focus_ring_target_ref}
                            data-flx="app.sidebar-nav.guild-folder-item.relative"
                        >
                            {if is_expanded {
                                folder_icon("app.sidebar-nav.guild-folder-item.render-expanded-folder-icon.folder-header-button")
                            } else {
                                collapsed_folder()
                            }}
                        </flx-app-guild-folder-item-frame>
                    </flx-app-guild-folder-item-toggle>
                </FocusRing>
            </Tooltip>
            <AnimatePresence initial={false}>{expanded_guilds}</AnimatePresence>
        </flx-app-guild-folder-item>
    }
}
