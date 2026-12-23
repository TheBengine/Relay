// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/UseGuildListItemInteraction.tsx

use super::use_guild_list_item_preload::use_guild_list_item_preload;
use crate::awaiting::rail_items::{
    guild_rail_icon_url, is_keyboard_activation_key, open_context_menu_from_event, select_guild,
    use_hover,
};
use crate::hooks::use_context_menu_hover_state::use_context_menu_hover_state;
use state::slots::{self, MenuFor};
use state::Guild;
use std::rc::Rc;
use ui::utils::image_cache_utils::load_image;
use ui::utils::use_image_recovery::use_recovering_background_image_url;
use crate::layout::direct_selection_origin::{mark_direct_selection, DirectSelectionSurface};
use view::prelude::*;

pub struct GuildListItemInteraction {
    pub hover_ref: Callback<Option<web::Element>>,
    pub is_hovering: bool,
    pub context_menu_open: bool,
    pub background_image: Option<Str>,
    pub handle_select: Callback,
    pub handle_key_down: Callback<KeyboardEvent>,
    pub handle_context_menu: Callback<MouseEvent>,
}

pub fn use_guild_list_item_interaction(
    guild: &Rc<Guild>,
    is_sorting_list: bool,
    item_ref: Ref<Option<HtmlElement>>,
) -> GuildListItemInteraction {
    let (hover_ref, is_hovering) = use_hover();
    let context_menu_open = use_context_menu_hover_state(item_ref, true);
    let (preload_channel_now, selected_channel_id) = use_guild_list_item_preload(guild, is_hovering, is_sorting_list);
    let icon_url = guild_rail_icon_url(guild, false);
    let hover_icon_url = guild_rail_icon_url(guild, true);
    let is_animatable_icon = hover_icon_url != icon_url;
    let loaded_animated_url = use_state(|| None::<Str>);
    let paintable_icon_url = use_recovering_background_image_url(icon_url.clone());
    let is_loaded = loaded_animated_url.get().as_ref() == Some(&hover_icon_url);
    let is_pointed_at = is_hovering || context_menu_open;
    use_effect(
        (hover_icon_url.clone(), is_animatable_icon, is_pointed_at, is_loaded),
        with!((hover_icon_url) move || {
            (is_animatable_icon && is_pointed_at && !is_loaded).then(|| {
                load_image(&hover_icon_url.clone(), move || loaded_animated_url.set(Some(hover_icon_url.clone())), || ())
            })
        }),
    );
    let guild_id = guild.id;
    let handle_select = use_callback((guild_id, preload_channel_now.clone(), selected_channel_id), move |()| {
        mark_direct_selection(DirectSelectionSurface::GuildRail);
        preload_channel_now.run();
        select_guild(guild_id, selected_channel_id);
    });
    let handle_key_down = use_callback(
        handle_select.clone(),
        with!((handle_select) move |event: KeyboardEvent| {
            if is_keyboard_activation_key(&event.key()) {
                event.prevent_default();
                handle_select.run();
            }
        }),
    );
    let guild = guild.clone();
    let handle_context_menu = use_callback(
        (guild.clone(), is_sorting_list),
        with!((guild) move |event: MouseEvent| {
            if is_sorting_list {
                return;
            }
            event.prevent_default();
            event.stop_propagation();
            let about = guild.clone();
            open_context_menu_from_event(&event, move |on_close| {
                slots::GUILD_CONTEXT_MENU.call(MenuFor { about: about.clone(), on_close })
            });
        }),
    );
    let displayed_icon_url = if is_animatable_icon && is_pointed_at && is_loaded { hover_icon_url } else { icon_url };
    GuildListItemInteraction {
        hover_ref,
        is_hovering,
        context_menu_open,
        background_image: paintable_icon_url.map(|_| format!("url({displayed_icon_url})").into()),
        handle_select,
        handle_key_down,
        handle_context_menu,
    }
}
