// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/GuildListItemContent.tsx

use super::guild_list_indicator::resolve_guild_list_indicator_bar_target;
use super::guild_list_item_presentation::GuildListItemPresentation;
use super::guild_list_item_props::GuildListItemProps;
use super::guild_list_item_tooltip::GuildListItemTooltip;
use super::use_guild_list_item_drag_and_drop::GuildListItemDragAndDrop;
use super::use_guild_list_item_interaction::use_guild_list_item_interaction;
use super::use_guild_list_item_state::use_guild_list_item_state;
use crate::layout::direct_selection_origin::{peek_direct_selection, DirectSelectionSurface};
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::tooltip::{Tooltip, TooltipMaxWidth, TooltipPosition, TooltipSize};
use view::prelude::*;
use view::LazyText;

#[component]
pub fn GuildListItemContent(
    item: GuildListItemProps,
    item_ref: Ref<Option<HtmlElement>>,
    drag_and_drop: GuildListItemDragAndDrop,
) -> Node {
    let GuildListItemProps { guild, is_selected, is_sorting_list, .. } = item.clone();
    let state = use_guild_list_item_state(&item);
    let interaction = use_guild_list_item_interaction(&guild, is_sorting_list, item_ref);
    let focusable_ref = use_ref(|| None::<HtmlElement>);
    let focus_ring_target_ref = use_ref(|| None::<HtmlElement>);
    let did_mount = use_ref(|| false);
    use_effect(is_selected, move || {
        let is_initial_mount = !did_mount.replace(true);
        let selected_from_this_row = peek_direct_selection(DirectSelectionSurface::GuildRail);
        if is_initial_mount || selected_from_this_row || !is_selected {
            return;
        }
        if let Some(focusable) = focusable_ref.get() {
            let nearest = web::ScrollIntoViewOptions::new();
            nearest.set_block(web::ScrollLogicalPosition::Nearest);
            focusable.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });
    let show_hover_state = interaction.is_hovering || interaction.context_menu_open;
    let show_guild_indicator = state.has_unread_messages || is_selected || show_hover_state;
    let (can_manage_guild, is_muted) = (state.can_manage_guild, state.is_muted);
    let (guild_counts, formatting_locale) = (state.guild_counts, state.formatting_locale.clone());
    let render_tooltip = with!((guild) move |()| {
        if is_sorting_list {
            return Node::Empty;
        }
        jsx! {
            <GuildListItemTooltip
                guild={&guild}
                canManageGuild={can_manage_guild}
                isMuted={is_muted}
                mutedText={state.muted_text.clone()}
                guildCounts={guild_counts}
                formattingLocale={formatting_locale.clone()}
                voiceRows={state.voice_rows.clone()}
                navigationKeybind={state.navigation_keybind.clone()}
            />
        }
    });
    jsx! {
        <Tooltip position={TooltipPosition::Right} maxWidth={TooltipMaxWidth::Xl} size={TooltipSize::Large} text={LazyText::Make(Callback::new(render_tooltip))}>
            <FocusRing
                focusTarget={focusable_ref}
                ringTarget={focus_ring_target_ref}
                offset={Offset::all(-2.0)}
                data-flx="app.sidebar-nav.guild-list-item-content.focus-ring"
            >
                <GuildListItemPresentation
                    guild={&guild}
                    isSortingList={is_sorting_list}
                    isSelected={is_selected}
                    contextMenuOpen={interaction.context_menu_open}
                    showGuildIndicator={show_guild_indicator}
                    indicatorTarget={resolve_guild_list_indicator_bar_target(is_selected, show_hover_state)}
                    backgroundImage={interaction.background_image}
                    iconBorderRadius={if is_selected || show_hover_state { "30%" } else { "50%" }}
                    mentionCount={state.mention_count}
                    canManageGuild={can_manage_guild}
                    hasVoiceActivity={state.has_voice_activity}
                    voiceBadgeActivity={state.voice_badge_activity}
                    guildAriaLabel={state.guild_aria_label}
                    focusRingTargetRef={focus_ring_target_ref}
                    dragAndDrop={&drag_and_drop}
                    onClick={interaction.handle_select}
                    onContextMenu={interaction.handle_context_menu}
                    onKeyDown={interaction.handle_key_down}
                    ref={drag_and_drop.drag_connector_ref.clone()}
                    ref={drag_and_drop.drop_connector_ref.clone()}
                    ref={interaction.hover_ref}
                    ref={focusable_ref}
                    ref={item_ref}
                    ref={item.scroll_target_ref}
                />
            </FocusRing>
        </Tooltip>
    }
}
