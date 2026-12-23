// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerGrid.tsx

use super::gif_picker_grid_data::*;
use super::gif_picker_grid_item::GifPickerGridItem;
use super::gif_picker_view::Store;
use crate::channel::pickers::shared::compute_columns::compute_masonry_columns;
use crate::channel::pickers::shared::masonry_virtual_grid::{MasonryTile, MasonryVirtualGrid, ShownTile};
use crate::channel::pickers::shared::use_scroller_viewport::ViewportSize;
use base::tr;
use css::GifPicker as styles;
use state::component_bus::ExpressionTab;
use state::expressions::gif_commands::{self, Gif};
use state::expressions::gif_slug_utils::resolve_share_id;
use state::{expression_picker, favorite_gif, favorite_memes, runtime_config};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use ui_base::utils::app_zoom::app_rem_scale;
use view::prelude::*;

const SUGGESTIONS_HEIGHT: f64 = 60.0;

/// Tells the provider which GIF is used, and answers what it calls it.
pub fn register_share(gif: &Gif, store: &Store) -> Option<Str> {
    let provider = untracked(|| runtime_config().gif_provider());
    let share_id = resolve_share_id(&provider, &gif.id, Some(&gif.slug), Some(&gif.url))?;
    let (id, term) = (share_id.clone(), store.search_term_now());
    view::spawn(async move { gif_commands::register_share(&id, &term).await });
    Some(share_id)
}

pub fn open_category(store: &Store, kind: CategoryKind, title: &str) {
    match kind {
        CategoryKind::Trending => store.go_to_trending(),
        CategoryKind::Category => store.go_to_category(title),
        CategoryKind::Favorites => {
            let favorites = favorite_gif();
            if untracked(|| favorites.save_gif_favorites_as_saved_media() && favorites.total_count() == 0) {
                expression_picker().set_tab(ExpressionTab::Memes);
            } else {
                store.go_to_favorites();
            }
        }
    }
}

#[component]
pub fn GifPickerGrid(
    store: Store,
    on_close: Option<Callback>,
    select_gif: Option<Callback<Rc<Gif>>>,
    viewport: ViewportSize,
    scroll_top: f64,
    on_content_size_change: Callback<Option<f64>>,
) -> Node {
    let columns = compute_masonry_columns(viewport.width, 2);
    let include_favorites_tile = select_gif.is_none();
    let items: Rc<[GridItem]> = use_computed(
        (columns, include_favorites_tile),
        with!((store) move || {
            let machine = store.machine();
            let items = if machine.is_showing_favorites() {
                build_favorite_gif_items(&runtime_config().gif_provider(), &favorite_gif().favorite_gifs())
            } else if machine.is_showing_featured() {
                build_featured_items(&FeaturedInput {
                    featured: &store.featured(),
                    favorite_gifs: &favorite_gif().favorite_gifs(),
                    favorite_memes: &favorite_memes().memes(),
                    use_saved_media_for_gif_favorites: favorite_gif().save_gif_favorites_as_saved_media(),
                    include_favorites_tile,
                    preview_seed: store.featured_favorite_preview_seed(),
                    favorite_title: tr!("Favourites"),
                    trending_title: tr!("Trending GIFs"),
                })
            } else {
                build_result_items(&store.gifs_to_render(), machine.is_loading(), columns)
            };
            items.into()
        }),
    );
    let tiles = use_memo(items.clone(), || {
        let tile = |item: &GridItem| MasonryTile {
            key: item.key(),
            ratio: item.ratio(),
            is_selectable: !matches!(item, GridItem::Skeleton(_)),
        };
        items.iter().map(tile).collect::<Rc<[_]>>()
    });
    let handle_select_by_key = use_callback(
        (items.clone(), on_close.clone(), select_gif.clone()),
        with!((items, store, on_close, select_gif) move |key: Str| match items.iter().find(|item| item.key() == key) {
            Some(GridItem::Category { kind, title, .. }) => open_category(&store, *kind, title),
            Some(GridItem::Gif { gif, .. }) => {
                register_share(gif, &store);
                if let Some(select_gif) = &select_gif {
                    select_gif.call(gif.clone());
                    if let Some(on_close) = &on_close {
                        on_close.run();
                    }
                }
            }
            _ => {}
        }),
    );
    let suggestions = store.suggestions();
    let suggestions_height = if suggestions.is_empty() { 0.0 } else { SUGGESTIONS_HEIGHT * app_rem_scale() };
    let tags = suggestions.iter().cloned().map(|suggestion| jsx! {
        <button key={suggestion.clone()} type="button" className={styles::suggestionTag}
            onClick={with!((store, suggestion) move || store.set_search_term(&suggestion))}
            data-flx="channel.pickers.gif.gif-picker-grid.suggestion-tag.set-search-term.button">{suggestion.clone()}</button>
    });
    let tags: Vec<Node> = tags.collect();
    let below = jsx! {
        <div style={style! { "padding" => rem_from_px(10.0) }} data-flx="channel.pickers.gif.gif-picker-grid.div">
            <div className={styles::suggestionsContainer} data-flx="channel.pickers.gif.gif-picker-grid.suggestions-container">
                {tags}
            </div>
        </div>
    };
    let render_item = move |tile: ShownTile| {
        let Some(item) = items.get(tile.index) else { return Node::Empty };
        let is_in_viewport =
            tile.coords.top + tile.coords.height > scroll_top && tile.coords.top < scroll_top + viewport.height;
        jsx! {
            <GifPickerGridItem key={item.key()} item={item.clone()} store={store.clone()} coords={tile.coords}
                isFocused={tile.is_focused} isInViewport={is_in_viewport} onClose={on_close.clone()}
                selectGif={select_gif.clone()} />
        }
    };
    jsx! {
        <MasonryVirtualGrid tiles={tiles} columns={columns} viewport={viewport} scrollTop={scroll_top}
            onContentSizeChange={on_content_size_change} onSelectItemKey={handle_select_by_key} renderItem={render_item}
            extra={below} extraHeight={suggestions_height} />
    }
}
