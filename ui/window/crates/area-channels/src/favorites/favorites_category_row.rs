// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FavoritesChannelListContent.tsx: FavoriteCategoryItem

use super::add_favorite_channel_modal;
use super::favorites_drag::{use_favorite_drag_and_drop, FavoriteDragItem, FAVORITES_CATEGORY, FAVORITES_CHANNEL};
use super::favorites_menus::FavoritesCategoryContextMenu;
use crate::layout::generic_channel_item::GenericChannelItem;
use base::tr;
use css::{ChannelItemSurface as surface, FavoritesChannelListContent as styles};
use icons::{CaretDownIcon, PlusIcon};
use state::messaging::favorites::{favorites, FavoriteCategory};
use ui::commands::context_menu_commands;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::state::keyboard_mode;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn FavoriteCategoryRow(category: FavoriteCategory, is_collapsed: bool) -> Node {
    let id = category.id.clone();
    let is_focused = use_state(|| false);
    let dnd = use_favorite_drag_and_drop(FavoriteDragItem::Category(id.clone()));
    let toggle = with!((id) move || favorites().toggle_category_collapsed(&id));
    let add = move || add_favorite_channel_modal::open(Some(id.clone()));
    let open_menu = with!((category) move |event: MouseEvent| {
        let menu = with!((category) move |on_close: Callback| jsx! { <FavoritesCategoryContextMenu category={category.clone()} onClose={on_close} /> });
        context_menu_commands::open_from_event(&event, menu, Default::default());
    });
    jsx! {
        <GenericChannelItem innerRef={dnd.row_ref} style={style! { "opacity" => if dnd.is_dragging { 0.5 } else { 1.0 } }}
            className={cx![
                styles::categoryItem,
                (dnd.over == Some(FAVORITES_CHANNEL), styles::favoriteItemOver),
                (keyboard_mode().enabled() && is_focused.get(), styles::keyboardFocus),
            ]}
            isOver={dnd.over == Some(FAVORITES_CATEGORY)} dropIndicator={dnd.drop_indicator} onClick={toggle} onContextMenu={open_menu}
            onFocus={move || is_focused.set(true)} onBlur={move || is_focused.set(false)}>
            <div className={styles::categoryContent} data-flx="app.favorites-channel-list-content.favorite-category-item.div">
                <span className={styles::categoryName} data-flx="app.favorites-channel-list-content.favorite-category-item.span">
                    {category.name.clone()}
                </span>
                <CaretDownIcon weight="bold" className={styles::categoryIcon}
                    style={style! { "transform" => format!("rotate({}deg)", if is_collapsed { -90 } else { 0 }) }}
                    data-flx="app.favorites-channel-list-content.favorite-category-item.caret-down-icon" />
            </div>
            <div className={styles::categoryActions} data-flx="app.favorites-channel-list-content.favorite-category-item.div--2">
                <div className={styles::hoverAffordance} data-flx="app.favorites-channel-list-content.favorite-category-item.div--3">
                    <Tooltip text={tr!("Add channel")}>
                        <FocusRing offset={Offset::all(-2.0)} ringClassName={surface::channelItemFocusRing}>
                            <button type="button" className={styles::categoryAddButton} aria-label={tr!("Add channel")}
                                onClick={move |event: MouseEvent| {
                                    event.stop_propagation();
                                    add();
                                }}
                                data-flx="app.favorites-channel-list-content.favorite-category-item.button.stop-propagation">
                                <PlusIcon weight="bold" className={styles::categoryAddButtonIcon}
                                    data-flx="app.favorites-channel-list-content.favorite-category-item.plus-icon" />
                            </button>
                        </FocusRing>
                    </Tooltip>
                </div>
            </div>
        </GenericChannelItem>
    }
}
