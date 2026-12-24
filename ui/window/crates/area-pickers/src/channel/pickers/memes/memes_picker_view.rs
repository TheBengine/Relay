// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/memes/MemesPickerView.tsx and MemesGrid.tsx

use super::media_format::ContentType;
use super::meme_grid_item::MemeGridItem;
use super::memes_picker_header::MemesPickerHeader;
use super::use_filtered_memes::filter_memes;
use crate::channel::pickers::shared::compute_columns::compute_masonry_columns;
use crate::channel::pickers::shared::gif_video_pool::use_gif_video_pool;
use crate::channel::pickers::shared::masonry_virtual_grid::{MasonryTile, MasonryVirtualGrid, ShownTile};
use crate::channel::pickers::shared::use_pooled_video::use_window_focus_video_control;
use crate::channel::pickers::shared::use_scroller_viewport::{use_scroller_viewport, ViewportSize};
use crate::channel::shared::picker_empty_state::PickerEmptyState;
use crate::expressions::expression_picker_popout::ExpressionPickerHeaderPortal;
use base::tr;
use css::GifPicker as gif_styles;
use icons::SmileySadIcon;
use state::expressions::favorite_meme::FavoriteMeme;
use state::favorite_memes;
use std::rc::Rc;
use ui::components::spinner::{Spinner, SpinnerSize};
use ui_base::hooks::use_search_input_autofocus;
use ui_base::scroller::{use_scroller, Scroller};
use view::prelude::*;

#[component]
fn MemesGrid(
    memes: Rc<Vec<Rc<FavoriteMeme>>>,
    on_close: Option<Callback>,
    viewport: ViewportSize,
    scroll_top: f64,
    on_content_size_change: Callback<Option<f64>>,
) -> Node {
    let tiles = use_memo(memes.clone(), || {
        let tile = |meme: &Rc<FavoriteMeme>| MasonryTile {
            key: meme.id.to_string().into(),
            ratio: f64::from(meme.height.clone().or(200)) / f64::from(meme.width.clone().or(200)),
            is_selectable: true,
        };
        memes.iter().map(tile).collect::<Rc<[_]>>()
    });
    let render_item = move |tile: ShownTile| {
        let Some(meme) = memes.get(tile.index) else { return Node::Empty };
        jsx! {
            <MemeGridItem key={meme.id.to_string()} meme={meme.clone()} coords={tile.coords} onClose={on_close.clone()}
                isFocused={tile.is_focused} />
        }
    };
    jsx! {
        <MasonryVirtualGrid tiles={tiles} columns={compute_masonry_columns(viewport.width, 1)} viewport={viewport}
            scrollTop={scroll_top} renderItem={render_item} onContentSizeChange={on_content_size_change} />
    }
}

#[component]
pub fn MemesPickerView(on_close: Option<Callback>) -> Node {
    let search_term = use_state(Str::default);
    let selected_filter = use_state(ContentType::default);
    let (memes, fetched) = (favorite_memes().memes(), favorite_memes().fetched());
    let pool = use_gif_video_pool();
    let scroller = use_scroller();
    let search_input = use_ref(|| None::<HtmlElement>);
    let estimated_content_size = use_state(|| None::<f64>);
    use_search_input_autofocus(search_input);
    let viewport = use_scroller_viewport(scroller);
    let (on_scroll, on_resize) = (viewport.use_scroll_handler(), viewport.use_resize_handler());
    use_window_focus_video_control(scroller, pool);
    let (term, filter) = (search_term.get(), selected_filter.get());
    use_effect((filter, term.clone()), move || viewport.jump_to_start_edge());
    let filtered = use_computed(
        (memes.clone(), filter, term.clone()),
        with!((memes, term) move || {
            Rc::new(filter_memes(&memes, filter, &term))
        }),
    );
    let clear = move || {
        search_term.set(Str::default());
        if let Some(input) = search_input.get() {
            let _ = input.focus();
        }
    };
    let header = jsx! {
        <ExpressionPickerHeaderPortal>
            <MemesPickerHeader searchTerm={term} onSearchTermChange={move |term: Str| search_term.set(term)} onClearSearch={clear}
                selectedFilter={filter} onFilterChange={move |filter: ContentType| selected_filter.set(filter)}
                inputRef={search_input} />
        </ExpressionPickerHeaderPortal>
    };
    let set_content_size = use_callback((), move |size: Option<f64>| estimated_content_size.set(size));
    if !fetched {
        return jsx! {
            <div className={gif_styles::gifPickerContainer} data-flx="channel.pickers.memes.memes-picker-view.div">
                {header}
                <div className={gif_styles::gifPickerMain} style={style! { "display" => "grid", "place-items" => "center" }}
                    data-flx="channel.pickers.memes.memes-picker-view.div--2">
                    <Spinner size={SpinnerSize::Large} />
                </div>
            </div>
        };
    }
    let empty = |title: Str, description: Str, outer: &'static str, inner: &'static str, header: Node| {
        jsx! {
            <div className={gif_styles::gifPickerContainer} data-flx={outer}>
                {header}
                <div className={gif_styles::gifPickerMain} data-flx={inner}>
                    <PickerEmptyState icon={SmileySadIcon::ICON} title={title} description={description} />
                </div>
            </div>
        }
    };
    if memes.is_empty() {
        return empty(
            tr!("No saved media"),
            tr!("Save some media from messages to get started!"),
            "channel.pickers.memes.memes-picker-view.div--3",
            "channel.pickers.memes.memes-picker-view.div--4",
            header,
        );
    }
    if filtered.is_empty() {
        return empty(
            tr!("No results"),
            tr!("Try a different search term or filter"),
            "channel.pickers.memes.memes-picker-view.div--5",
            "channel.pickers.memes.memes-picker-view.div--6",
            header,
        );
    }
    let size = viewport.size();
    jsx! {
        <div className={gif_styles::gifPickerContainer} data-flx="channel.pickers.memes.memes-picker-view.div--7">
            {header}
            <div className={gif_styles::gifPickerMain} data-flx="channel.pickers.memes.memes-picker-view.div--8">
                <div className={gif_styles::autoSizerWrapper} data-flx="channel.pickers.memes.memes-picker-view.div--9">
                    <Scroller handle={scroller} className={gif_styles::virtualList} onScroll={on_scroll}
                        onResize={on_resize} estimatedContentSize={estimated_content_size.get()} fade={false}
                        key="memes-picker-grid-scroller" style={style! { "height" => "100%", "width" => "100%" }}
                        data-flx="channel.pickers.memes.memes-picker-view.scroller">
                        {(size.width > 0.0 && size.height > 0.0).then(|| jsx! {
                            <MemesGrid memes={filtered} onClose={on_close} viewport={size} scrollTop={viewport.scroll_top()}
                                onContentSizeChange={set_content_size} />
                        })}
                    </Scroller>
                </div>
            </div>
        </div>
    }
}
