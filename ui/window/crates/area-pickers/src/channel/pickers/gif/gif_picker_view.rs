// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerView.tsx

use super::gif_picker_grid::GifPickerGrid;
use super::gif_picker_header::GifPickerHeader;
use super::gif_picker_loading_skeleton_grid::GifPickerLoadingSkeletonGrid;
use super::gif_picker_state::GifPickerState;
use super::import_favorite_gifs_modal::ImportFavoriteGifsModal;
use crate::channel::pickers::shared::gif_video_pool::use_gif_video_pool;
use crate::channel::pickers::shared::use_pooled_video::use_window_focus_video_control;
use crate::channel::pickers::shared::use_scroller_viewport::use_scroller_viewport;
use crate::channel::shared::picker_empty_state::PickerEmptyState;
use crate::expressions::expression_picker_popout::{use_has_expression_picker_header, ExpressionPickerHeaderPortal};
use base::tr;
use css::GifPicker as styles;
use icons::{IconRef, SmileySadIcon, StarIcon, WarningCircleIcon};
use state::expressions::favorite_gif_commands::refresh_favorite_gif_previews;
use state::expressions::gif_commands::Gif;
use state::favorite_gif;
use state::slots::{SaveFile, SAVE_FILE};
use std::rc::Rc;
use ui::commands::modal_commands::{self, modal};
use ui::components::spinner::{Spinner, SpinnerSize};
use ui_base::hooks::use_search_input_autofocus;
use ui_base::scroller::{use_scroller, Scroller};
use view::prelude::*;

/// Never another one: compared by address.
#[derive(Clone)]
pub struct Store(Rc<GifPickerState>);
impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl std::ops::Deref for Store {
    type Target = GifPickerState;
    fn deref(&self) -> &GifPickerState {
        &self.0
    }
}

fn open_import() {
    modal_commands::push(modal(|| jsx! { <ImportFavoriteGifsModal /> }));
}

fn export_favorites() {
    let entries = untracked(|| favorite_gif().favorite_gifs());
    let urls: Vec<&str> = entries.iter().map(|entry| entry.url.trim()).filter(|url| !url.is_empty()).collect();
    if urls.is_empty() {
        return;
    }
    let text = String::from(js_sys::encode_uri_component(&(urls.join("\n") + "\n")));
    let src = format!("data:text/plain;charset=utf-8,{text}").into();
    SAVE_FILE.call(SaveFile { src, name: "fluxer-favorite-gifs.txt".into() });
}

#[component]
pub fn GifPickerView(on_close: Option<Callback>, select_gif: Option<Callback<Rc<Gif>>>) -> Node {
    let store = use_memo((), || Store(GifPickerState::new()));
    let has_header = use_has_expression_picker_header();
    let pool = use_gif_video_pool();
    let scroller = use_scroller();
    let search_input = use_ref(|| None::<HtmlElement>);
    let estimated_content_size = use_state(|| None::<f64>);
    use_search_input_autofocus(search_input);
    let viewport = use_scroller_viewport(scroller);
    let (on_scroll, on_resize) = (viewport.use_scroll_handler(), viewport.use_resize_handler());
    use_window_focus_video_control(scroller, pool);
    use_effect(
        (),
        with!((store) move || {
            store.ensure_featured_loaded();
            move || store.dispose()
        }),
    );
    let machine = store.machine();
    use_effect(machine.view(), move || viewport.jump_to_start_edge());
    let term = machine.search_term().clone();
    let renders_results = machine.should_render_search_results();
    use_effect(
        (machine.is_loading(), renders_results, term.clone()),
        with!((machine) move || {
            if if renders_results { !machine.is_loading() } else { term.trim().is_empty() } {
                viewport.jump_to_start_edge();
            }
        }),
    );
    let count = favorite_gif().total_count();
    let is_showing_favorites = machine.is_showing_favorites();
    use_effect((is_showing_favorites, count), move || {
        if is_showing_favorites && count > 0 {
            view::spawn(refresh_favorite_gif_previews());
        }
    });
    let on_content_size_change = use_callback((), move |size: Option<f64>| estimated_content_size.set(size));
    let is_own = select_gif.is_none();
    let header = jsx! {
        <GifPickerHeader store={store.clone()} inputRef={search_input}
            onImport={is_own.then(|| Callback::new(|()| open_import()))}
            onExport={is_own.then(|| Callback::new(|()| export_favorites()))} canExport={count > 0} />
    };
    let header = if has_header {
        jsx! { <ExpressionPickerHeaderPortal>{header}</ExpressionPickerHeaderPortal> }
    } else {
        jsx! {
            <div className={styles::mobileHeaderWrapper} data-flx="channel.pickers.gif.gif-picker-view.mobile-header-wrapper">
                {header}
            </div>
        }
    };
    let page = |outer: &'static str, inner: &'static str, style: Option<Style>, content: Node| {
        jsx! {
            <div className={styles::gifPickerContainer} data-flx={outer}>
                {header}
                <div className={styles::gifPickerMain} style={style} data-flx={inner}>{content}</div>
            </div>
        }
    };
    let empty = |icon: IconRef, title: Str, description: Str| {
        jsx! {
            <PickerEmptyState icon={icon} title={title} description={description} />
        }
    };
    if machine.is_waiting_for_landing_page() {
        return page(
            "channel.pickers.gif.gif-picker-view.gif-picker-container",
            "channel.pickers.gif.gif-picker-view.gif-picker-main",
            Some(style! { "display" => "grid", "place-items" => "center" }),
            jsx! { <Spinner size={SpinnerSize::Large} /> },
        );
    }
    if machine.should_show_loading_skeleton() {
        return page(
            "channel.pickers.gif.gif-picker-view.gif-picker-container--skeleton",
            "channel.pickers.gif.gif-picker-view.gif-picker-main--skeleton",
            None,
            jsx! { <GifPickerLoadingSkeletonGrid key={store.loading_skeleton_key()} /> },
        );
    }
    if machine.should_show_no_results() {
        return page(
            "channel.pickers.gif.gif-picker-view.gif-picker-container--2",
            "channel.pickers.gif.gif-picker-view.gif-picker-main--2",
            None,
            empty(SmileySadIcon::ICON, tr!("No search results"), tr!("Try another search term")),
        );
    }
    if machine.should_show_error() {
        return page(
            "channel.pickers.gif.gif-picker-view.gif-picker-container--error",
            "channel.pickers.gif.gif-picker-view.gif-picker-main--error",
            None,
            empty(WarningCircleIcon::ICON, tr!("GIFs could not load"), tr!("Check your connection and try again.")),
        );
    }
    if is_showing_favorites && count == 0 {
        return page(
            "channel.pickers.gif.gif-picker-view.gif-picker-container--3",
            "channel.pickers.gif.gif-picker-view.gif-picker-main--3",
            None,
            empty(StarIcon::ICON, tr!("No favourite GIFs yet"), tr!("Star a GIF or import a list to see it here.")),
        );
    }
    let size = viewport.size();
    let grid = (size.width > 0.0 && size.height > 0.0).then(|| jsx! {
        <GifPickerGrid store={store} onClose={on_close} selectGif={select_gif} viewport={size} scrollTop={viewport.scroll_top()}
            onContentSizeChange={on_content_size_change} />
    });
    page(
        "channel.pickers.gif.gif-picker-view.gif-picker-container--4",
        "channel.pickers.gif.gif-picker-view.gif-picker-main--4",
        None,
        jsx! {
            <div className={styles::autoSizerWrapper} data-flx="channel.pickers.gif.gif-picker-view.auto-sizer-wrapper">
                <Scroller handle={scroller} className={styles::virtualList} contentClassName={styles::scrollContent}
                    onScroll={on_scroll} onResize={on_resize}
                    estimatedContentSize={estimated_content_size.get()} fade={false} key="gif-picker-grid-scroller"
                    style={style! { "height" => "100%", "width" => "100%" }}
                    data-flx="channel.pickers.gif.gif-picker-view.virtual-list">{grid}</Scroller>
            </div>
        },
    )
}
