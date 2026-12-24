// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/GuildsLayout.tsx (GuildList)

use ui_base::hooks::{use_roving_focus_list, RovingFocus};
use super::dm_visibility::{
    dm_list_rows, resolve_pinned_call_channel, unread_dm_channels, use_dm_channel_visibility, Channels,
};
use super::guild_folders::apply_guild_folder_drop;
use super::guild_list_dm_animation::{use_frame_batched_dm_list_rows, DMListRow, DM_LIST_REMOVAL_DELAY_MS};
use super::guild_list_scroll::use_guild_list_scroll;
use super::guild_rail_layout_animation::{use_guild_rail, GuildRailLayoutItem};
use super::navigation_rows::{
    create_guild_navigation_rows, guild_navigation_indexes, guild_navigation_visibility, has_gap_after,
    selected_guild_navigation_index, selected_guild_navigation_key, GuildNavigationRowsRequest,
};
use super::row_contents::RowContents;
use super::rows::{GuildDragItem, GuildDropResult};
use super::scroll_targets::{
    create_guild_target_rows, resolve_guild_target_bounds, GuildScrollIndicators, GUILD_LIST_SCROLLER_IDENTITY,
};
use crate::stores::rail;
use crate::hooks::navigation_list::{
    use_navigation_list, NavigationAlignment, NavigationList, NavigationListOptions, NavigationRow,
};
use crate::layout::direct_selection_origin::{consume_direct_selection, DirectSelectionSurface};
use crate::layout::dnd::dnd_types::DragItemType;
use base::{tr, Id};
use css::GuildsLayout as styles;
use rustc_hash::FxHashSet;
use std::rc::Rc;
use ui::accessibility::accessibility;
use ui::hooks_shared::{
    use_hover_deferred_ordered_items, HoverDeferredOrder, Shared,
};
use ui::scroller::{use_scroller, Reveal, Scroller, ScrollerHandle};
use ui::unread_indicators::{use_floating_unread_target_registry, FloatingUnreadTarget, VerticalEdge};
use ui::utils::later;
use ui_base::dnd::{use_drag_auto_scroll, use_drag_layer, use_stale_drag_recovery, DragAutoScrollAxis};
use ui_base::state::keyboard_mode;
use view::prelude::*;

const UNAVAILABLE_INDICATOR_DEBOUNCE_MS: i32 = 1500;
const GUILD_LIST_FOCUSABLE_SELECTOR: &str = "[data-guild-list-focus-item=\"true\"]";

/// How many communities are out, still a moment after they are back.
fn use_visible_unavailable_count() -> usize {
    let unavailable = rail::total_unavailable_guilds();
    let visible = use_state(|| unavailable);
    let hide_timer = use_ref(|| None::<Timer>);
    use_effect(unavailable, move || {
        if unavailable > 0 {
            hide_timer.set(None);
            visible.set(unavailable);
        } else if hide_timer.with(Option::is_none) {
            hide_timer.set(Some(Timer::after(UNAVAILABLE_INDICATOR_DEBOUNCE_MS, move || {
                later(hide_timer.take());
                visible.set(0);
            })));
        }
    });
    use_effect((), move || move || hide_timer.set(None));
    visible.get()
}

struct InlineDMs {
    rows: Shared<DMListRow>,
    on_hover_start: Callback<Id>,
    on_hover_end: Callback<Id>,
    on_removal_animation_complete: Callback<Id>,
}

/// The direct messages in the rail.
fn use_inline_dms(is_dragging: bool, reduced_motion: bool) -> InlineDMs {
    let read_state_version = rail::private_channel_version();
    let dm_channels = rail::dm_channels();
    let unread = use_memo((dm_channels.clone(), read_state_version), || unread_dm_channels(&dm_channels));
    let unread_ids: Rc<FxHashSet<Id>> =
        use_memo(unread.clone(), || Rc::new(unread.iter().map(|channel| channel.id).collect()));
    let hovered = use_state(|| None::<Id>);
    let ordered_unread = use_hover_deferred_ordered_items(HoverDeferredOrder {
        items: unread.clone(),
        get_key: |channel| channel.id,
        same: Rc::ptr_eq,
        is_hovering_dynamic_item: hovered.get().is_some(),
        release_token: read_state_version,
    });
    let removal_delay_ms = if reduced_motion { 0 } else { DM_LIST_REMOVAL_DELAY_MS };
    let visibility = use_dm_channel_visibility(&unread, &ordered_unread, &unread_ids, removal_delay_ms);
    let direct_messages_disabled = rail::direct_messages_disabled();
    let pinned = resolve_pinned_call_channel(direct_messages_disabled);
    let hidden = rail::inline_dms_collapsed() || direct_messages_disabled;
    let visible = visibility.visible_channels.get();
    let target_rows: Shared<DMListRow> = use_memo((visible.clone(), hidden, pinned.clone(), unread.clone()), || {
        let shown = if hidden { Channels::default() } else { visible };
        dm_list_rows(pinned, &shown, &unread_ids).into()
    });
    let rows = use_frame_batched_dm_list_rows(&target_rows, is_dragging);
    use_effect(
        (hovered.get(), rows.clone()),
        with!((rows) move || {
            let Some(id) = hovered.get() else { return };
            if !rows.iter().any(|row| row.channel.id == id && !row.pending_removal) {
                hovered.set(None);
            }
        }),
    );
    InlineDMs {
        rows,
        on_hover_start: use_callback((), move |id| hovered.set(Some(id))),
        on_hover_end: use_callback((), move |id| {
            if hovered.get() == Some(id) {
                hovered.set(None);
            }
        }),
        on_removal_animation_complete: use_callback((), move |id| visibility.remove(id)),
    }
}

/// Brings the row of a page into view that was opened from somewhere else.
fn use_reveal_selected(navigation: &NavigationList, selected: &Option<Str>, pathname: &str) {
    let previous = use_ref(|| (selected.clone(), pathname.to_owned()));
    let deps = (pathname.to_owned(), navigation.scroll_to_key.clone(), selected.clone());
    use_effect(deps.clone(), move || {
        let (pathname, scroll_to_key, selected) = deps;
        let (previous_selected, previous_pathname) = previous.replace((selected.clone(), pathname.clone()));
        let selected_from_rail = consume_direct_selection(DirectSelectionSurface::GuildRail);
        if selected == previous_selected || pathname == previous_pathname || selected_from_rail {
            return;
        }
        if let Some(selected) = selected {
            scroll_to_key.call((selected, NavigationAlignment::Auto));
        }
    });
}

fn reveal(scroller: ScrollerHandle, node: &HtmlElement, edge: VerticalEdge) {
    let how = Reveal {
        alignment: Some(NavigationAlignment::from(edge).into()),
        animate: accessibility().use_smooth_scrolling(),
        ..Reveal::default()
    };
    scroller.reveal_element(node, how);
}

/// The rail at the left: direct messages, communities and folders.
#[component]
pub fn GuildList(inert: bool) -> Node {
    let is_dragging = use_drag_layer(|monitor| {
        let dragged = monitor.get_item_type().filter(|_| monitor.is_dragging());
        dragged.is_some_and(|kind| [DragItemType::GuildItem.as_str(), DragItemType::GuildFolder.as_str()].contains(&kind))
    });
    use_stale_drag_recovery(is_dragging);
    let reduced_motion = accessibility().use_reduced_motion();
    let visibility = guild_navigation_visibility();
    let organized_items = rail::organized_guild_list();
    let visiting_guilds = rail::visiting_guilds();
    let navigation_indexes =
        use_memo(organized_items.clone(), || Rc::new(guild_navigation_indexes(&organized_items)));
    let scroller = use_scroller();
    let pathname = router::use_location().pathname();
    let keyboard_mode_enabled = keyboard_mode().enabled();
    let visible_unavailable_count = use_visible_unavailable_count();
    let has_unavailable_guilds = visible_unavailable_count > 0;
    let registry = use_floating_unread_target_registry();
    let get_scroll_element = use_callback((), move |()| scroller.viewport());
    use_drag_auto_scroll(is_dragging, DragAutoScrollAxis::Vertical, get_scroll_element);
    let dms = use_inline_dms(is_dragging, reduced_motion);
    let revision = |row: &DMListRow| format!("{}:{}", row.channel.id, row.pending_removal);
    let dm_layout_revision: Str = dms.rows.iter().map(revision).collect::<Vec<_>>().join("|").into();
    let dm_layout_removing = dms.rows.iter().any(|row| row.pending_removal);
    let guild_rail = use_guild_rail(&dm_layout_revision, reduced_motion);
    let should_render_guild_list_items = has_unavailable_guilds || !organized_items.is_empty();
    let selected_guild_index = selected_guild_navigation_index(&pathname, &navigation_indexes);
    let roving_focus_ref = use_roving_focus_list(RovingFocus {
        enabled: keyboard_mode_enabled,
        restore_focus_on_window_focus: false,
        ..RovingFocus::new(GUILD_LIST_FOCUSABLE_SELECTOR)
    });
    let on_guild_drop = use_callback(
        organized_items.clone(),
        with!((organized_items) move |(item, result): (GuildDragItem, GuildDropResult)| {
            if let Some(folders) = apply_guild_folder_drop(&rail::guild_folders(), &organized_items, &item, &result) {
                rail::update_guild_folders(folders);
            }
        }),
    );
    let rows = use_memo(
        (has_unavailable_guilds, is_dragging, organized_items.clone(), dms.rows.clone(), visibility, visiting_guilds.clone()),
        || {
            Shared::new(create_guild_navigation_rows(GuildNavigationRowsRequest {
                has_unavailable_guilds,
                is_dragging,
                organized_items: &organized_items,
                should_render_guild_list_items,
                visible_dm_list_rows: &dms.rows,
                visibility,
                visiting_guilds: &visiting_guilds,
            }))
        },
    );
    let navigation_rows: Shared<NavigationRow> =
        use_memo(rows.clone(), || rows.iter().map(|row| row.nav.clone()).collect());
    let selected_key = selected_guild_navigation_key(&pathname, &organized_items, &dms.rows, visibility);
    let navigation = use_navigation_list(NavigationListOptions {
        scroller,
        rows: navigation_rows,
        focusable_selector: GUILD_LIST_FOCUSABLE_SELECTOR,
        keyboard_navigation_enabled: keyboard_mode_enabled,
        preferred_active_key: selected_key.clone(),
    });
    use_reveal_selected(&navigation, &selected_key, &pathname);
    let (on_scroll, on_wheel) = use_guild_list_scroll(scroller, is_dragging);
    let expanded = rail::expanded_folder_ids();
    let target_rows_deps = (organized_items.clone(), dms.rows.clone(), expanded);
    let target_rows =
        use_memo(target_rows_deps.clone(), || Rc::new(create_guild_target_rows(&organized_items, &dms.rows)));
    let NavigationList { get_row_bounds, scroll_to_key, .. } = navigation.clone();
    let get_target_bounds = use_callback(
        (get_row_bounds.clone(), target_rows_deps.clone()),
        with!((get_row_bounds, target_rows) move |targets: Vec<FloatingUnreadTarget>| {
            resolve_guild_target_bounds(&targets, &target_rows, registry, scroller.viewport(), &get_row_bounds)
        }),
    );
    let mounted_target_frame = use_ref(|| None::<Frame>);
    use_effect((), move || move || mounted_target_frame.set(None));
    let scroll_to_target = use_callback(
        (scroll_to_key.clone(), target_rows_deps),
        with!((scroll_to_key, target_rows) move |(id, edge): (Str, VerticalEdge)| {
            if let Some(node) = registry.get_target_node(&id) {
                reveal(scroller, &node, edge);
                return true;
            }
            let Some(row) = target_rows.get(&id) else { return false };
            if !scroll_to_key.call((row.row_key.clone(), edge.into())) {
                return false;
            }
            mounted_target_frame.set(Some(Frame::next(move |_| {
                if let Some(node) = registry.get_target_node(&id) {
                    reveal(scroller, &node, edge);
                }
            })));
            true
        }),
    );
    let get_target_node = use_callback((), move |id: Str| registry.get_target_node(&id));
    let contents = RowContents {
        pathname,
        is_dragging,
        organized_items: organized_items.clone(),
        should_render_guild_list_items,
        visible_unavailable_count,
        guild_navigation_indexes: navigation_indexes,
        selected_guild_index,
        registry,
        register_scroll_target: use_callback((), move |id: Str| registry.register(id)),
        on_guild_drop,
        on_dm_hover_start: dms.on_hover_start,
        on_dm_hover_end: dms.on_hover_end,
        on_dm_removal_animation_complete: dms.on_removal_animation_complete,
    };
    let items: Vec<Node> = rows.iter().enumerate().map(|(index, row)| {
        let gap = has_gap_after(&row.kind, rows.get(index + 1).map(|next| &next.kind));
        let padding_bottom = if gap { "var(--guild-list-item-gap)" } else { "0px" };
        let position = navigation.row_list_position(index);
        let (role, data_flx) = if position.is_some() {
            ("listitem", "app.guilds-layout.render-guild-navigation-list-item.listitem")
        } else {
            ("presentation", "app.guilds-layout.render-guild-navigation-list-item.presentation")
        };
        jsx! {
            <GuildRailLayoutItem
                key={row.nav.key.clone()}
                rail={guild_rail}
                rowKey={row.nav.key.clone()}
                layoutRevision={dm_layout_revision.clone()}
                removing={dm_layout_removing}
                paused={is_dragging}
                reducedMotion={reduced_motion}
                data-navigation-index={index}
                role={role}
                aria-posinset={position.map(|position| position.position)}
                aria-setsize={position.map(|position| position.set_size)}
                style={style! { "width" => "100%", "padding-bottom" => padding_bottom }}
                data-flx={data_flx}
            >
                {contents.render(&row.kind)}
            </GuildRailLayoutItem>
        }
    }).collect();
    jsx! {
        <nav className={styles::guildListScrollerWrapper} inert={inert} aria-label={tr!("Communities sidebar")}
            data-jump-section="communities" data-flx="app.guilds-layout.guild-list.guild-list-scroller-wrapper">
            <Scroller key={GUILD_LIST_SCROLLER_IDENTITY} handle={scroller} className={styles::guildListScrollContainer}
                showTrack={false} onScroll={on_scroll} onWheel={on_wheel}
                data-flx="app.guilds-layout.guild-list.guild-list-scroll-container">
                <div className={styles::guildListContent} ref={roving_focus_ref} ref={navigation.navigation_ref.clone()}
                    onKeyDownCapture={navigation.on_key_down_capture.clone()}
                    onFocusCapture={navigation.on_focus_capture.clone()}
                    onBlurCapture={navigation.on_blur_capture.clone()}
                    role="list" data-flx="app.guilds-layout.guild-list.guild-list-content">
                    {items}
                </div>
            </Scroller>
            <GuildScrollIndicators
                dmListRows={dms.rows}
                getTargetBounds={get_target_bounds}
                getTargetNode={get_target_node}
                label={tr!("New")}
                measurementRevision={navigation.layout_revision}
                organizedItems={organized_items}
                scrollToTarget={scroll_to_target}
                scroller={scroller}
            />
        </nav>
    }
}
