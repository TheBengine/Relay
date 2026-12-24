// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerGridItem.tsx

use super::gif_picker_grid::{open_category, register_share};
use super::gif_picker_grid_data::{CategoryKind, GridItem};
use super::gif_picker_media_kind::resolves_to_video;
use super::gif_picker_view::Store;
use crate::channel::pickers::shared::gif_video_pool::use_gif_video_pool;
use crate::channel::pickers::shared::picker_thumbnail::PickerThumbnail;
use crate::channel::pickers::shared::tile_flow_solver::TileBox;
use crate::channel::pickers::shared::use_pooled_video::{use_pooled_video, PooledVideoOptions};
use base::tr;
use css::GifPicker as styles;
use icons::{StarIcon, TrendUpIcon, Weight};
use state::component_bus::{GifSelect, GIF_SELECT};
use state::expressions::favorite_gif_commands::{
    add_favorite_gif_from_media, remove_favorite_gif_by_url, FavoriteGifFromMediaParams,
};
use state::expressions::favorite_gif_utils::{find_favorite_meme_for_gif, is_gif_favorite_active};
use state::expressions::favorite_meme_commands::{
    create_favorite_meme_from_url, delete_favorite_meme, FavoriteMemeFromUrl,
};
use state::expressions::favorite_meme_utils::derive_default_name_from_embed_media;
use state::expressions::gif_commands::Gif;
use state::expressions::gif_slug_utils::{resolve_share_id, resolve_share_url};
use state::input::keyboard_utils::is_keyboard_activation_key;
use state::messaging::media_proxy_utils::build_static_gif_preview_url;
use state::{favorite_gif, favorite_memes, runtime_config};
use std::rc::Rc;
use ui::utils::thumb_hash::decode_thumb_hash_data_url;
use ui_base::accessibility::accessibility;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::theme::rem_from_px;
use ui_base::tooltip::{Tooltip, TooltipPosition};
use view::prelude::*;

struct Preview {
    /// Empty: there is none.
    proxy_src: Str,
    source_url: Str,
    is_video: bool,
    placeholder: Option<Str>,
}

fn preview_of(item: &GridItem) -> Preview {
    let (proxy_src, source_url, content_type) = match item {
        GridItem::Gif { gif, content_type, .. } => (gif.proxy_src.clone(), gif.src.clone(), content_type.clone()),
        GridItem::Category { preview_url, preview_proxy_src, preview_content_type, .. } => {
            (preview_proxy_src.clone(), preview_url.clone(), preview_content_type.clone())
        }
        GridItem::Skeleton(_) => Default::default(),
    };
    let placeholder = match item {
        GridItem::Gif { gif, favorite_url, .. } => {
            let own = gif.placeholder.clone().filter(|placeholder| !placeholder.is_empty());
            own.or_else(|| favorite_gif().find_by_url(favorite_url.as_ref().unwrap_or(&gif.url))?.placeholder.clone())
        }
        _ => None,
    };
    let is_video = !proxy_src.is_empty() && resolves_to_video(&content_type, &proxy_src, &source_url);
    Preview { proxy_src, source_url, is_video, placeholder }
}

fn choose_gif(
    gif: &Rc<Gif>,
    is_favorite_entry: bool,
    shift: bool,
    store: &Store,
    select_gif: Option<&Callback<Rc<Gif>>>,
    on_close: Option<&Callback>,
) {
    let close = || {
        if let Some(on_close) = on_close {
            on_close.run()
        }
    };
    if let Some(select_gif) = select_gif {
        register_share(gif, store);
        select_gif.call(gif.clone());
        close();
        return;
    }
    let gif = if is_favorite_entry {
        gif.clone()
    } else {
        let Some(share_id) = register_share(gif, store) else { return };
        let provider = untracked(|| runtime_config().gif_provider());
        let url = resolve_share_url(&provider, &gif.url, Some(&share_id));
        Rc::new(Gif { id: share_id, url, ..(**gif).clone() })
    };
    let auto_send = untracked(|| accessibility().auto_send_klipy_gifs()) && !shift;
    GIF_SELECT.dispatch(GifSelect { gif, auto_send });
    if !shift {
        close();
    }
}

#[component]
pub fn GifPickerGridItem(
    item: GridItem,
    store: Store,
    coords: TileBox,
    is_focused: bool,
    is_in_viewport: bool,
    on_close: Option<Callback>,
    select_gif: Option<Callback<Rc<Gif>>>,
) -> Node {
    let is_hovering = use_state(|| false);
    let is_pending = use_state(|| false);
    let video_container = use_ref(|| None::<HtmlElement>);
    let pool = use_gif_video_pool();
    let preview = preview_of(&item);
    let video_thumb_hash = use_memo((preview.is_video, preview.placeholder.clone()), || {
        decode_thumb_hash_data_url(preview.placeholder.as_deref().filter(|_| preview.is_video)?)
    });
    let animates_all = accessibility().animate_gif_picker();
    let should_animate = animates_all || is_hovering.get() || is_focused;
    let still_src = (!animates_all && !preview.proxy_src.is_empty())
        .then(|| build_static_gif_preview_url(&preview.proxy_src, None, None));
    let thumbnail_src = if should_animate { preview.proxy_src.clone() } else { still_src.clone().unwrap_or_default() };
    use_pooled_video(PooledVideoOptions {
        src: (preview.is_video && is_in_viewport && should_animate).then(|| preview.proxy_src.clone()),
        container: video_container,
        pool,
        playback_start_time: None,
    });
    let key = item.key();
    let enter = move |event: PointerEvent| {
        if event.pointer_type() == "mouse" {
            is_hovering.set(true)
        }
    };
    let leave = move || is_hovering.set(false);
    let thumbnail = |src: Str, alt: Str| {
        jsx! {
            <PickerThumbnail src={src} alt={alt} className={styles::gif} placeholder={preview.placeholder.clone()} />
        }
    };
    let (gif, favorite_url) = match item {
        GridItem::Skeleton(_) => {
            return jsx! {
                <div className={cx![styles::gridItem, styles::skeletonItem, (is_focused, styles::gridItemFocused)]}
                    style={coords.style()} data-grid-item={key} data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item">
                    <div className={styles::gifMediaContainer}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.gif-media-container">
                        <div className={styles::gifVideoContainer}
                            data-flx="channel.pickers.gif.gif-picker-grid-item.gif-video-container" />
                    </div>
                </div>
            }
        }
        GridItem::Category { kind, title, .. } => {
            let open = Callback::new(with!((title) move |()| open_category(&store, kind, &title)));
            let icon = match kind {
                CategoryKind::Favorites => jsx! {
                    <StarIcon className={styles::gridItemIcon} data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-icon" />
                },
                CategoryKind::Trending => jsx! {
                    <TrendUpIcon className={styles::gridItemIcon}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-icon--2" />
                },
                CategoryKind::Category => Node::Empty,
            };
            let has_preview = !preview.proxy_src.is_empty() && !preview.source_url.is_empty();
            let media = has_preview.then(|| {
                let media = if preview.is_video {
                    jsx! {
                        <div ref={video_container} className={styles::gifVideoContainer}
                            data-flx="channel.pickers.gif.gif-picker-grid-item.gif-video-container--2">
                            {still_src.map(|src| thumbnail(src, "".into()))}
                        </div>
                    }
                } else {
                    thumbnail(thumbnail_src, "".into())
                };
                jsx! {
                    <div className={styles::gifMediaContainer}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.gif-media-container--2">{media}</div>
                }
            });
            let key_down = with!((open) move |event: KeyboardEvent| {
                if is_keyboard_activation_key(&event.key()) {
                    event.prevent_default();
                    open.run();
                }
            });
            return jsx! {
                <div role="button" tabIndex={0}
                    className={cx![styles::gridItem, styles::gridItemCategory,
                        (kind == CategoryKind::Favorites, styles::gridItemFavorites),
                        (!has_preview, styles::gridItemCategoryEmpty), (is_focused, styles::gridItemFocused)]}
                    onClick={open} onKeyDown={key_down} onPointerEnter={enter} onPointerLeave={leave} style={coords.style()}
                    data-grid-item={key} aria-label={tr!("Open {title}", title = title.clone())}
                    data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item.click">
                    {media}
                    <div className={styles::gridItemBackdrop}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-backdrop" />
                    <div className={styles::gridItemCategoryTitle}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-category-title">
                        {icon}
                        <div className={styles::gridItemCategoryTitleText}
                            data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-category-title-text">{title}</div>
                    </div>
                </div>
            };
        }
        GridItem::Gif { gif, favorite_url, .. } => (gif, favorite_url),
    };
    let label = if select_gif.is_some() {
        tr!("Select GIF {title}", title = gif.title.clone())
    } else {
        tr!("Send GIF {title}", title = gif.title.clone())
    };
    let favorite_button = select_gif.is_none().then(|| {
        jsx! {
            <FavoriteButton gif={gif.clone()} favoriteUrl={favorite_url.clone().unwrap_or_else(|| gif.url.clone())}
                isPending={is_pending} />
        }
    });
    let has_thumbnail_content = !preview.proxy_src.is_empty() || preview.placeholder.is_some();
    let media = if preview.is_video {
        let still = still_src.map(|src| thumbnail(src, "".into())).or_else(|| {
            video_thumb_hash.map(|url| jsx! {
            <img src={url} alt="" aria-hidden="true" data-flx="channel.pickers.gif.gif-picker-grid-item.img--2" />
        })
        });
        jsx! {
            <div ref={video_container} className={styles::gifVideoContainer}
                data-flx="channel.pickers.gif.gif-picker-grid-item.gif-video-container--3">{still}</div>
        }
    } else if has_thumbnail_content {
        thumbnail(thumbnail_src, gif.title.clone())
    } else {
        Node::Empty
    };
    let choose = Callback::new(move |shift: bool| {
        choose_gif(&gif, favorite_url.is_some(), shift, &store, select_gif.as_ref(), on_close.as_ref());
    });
    let key_down = with!((choose) move |event: KeyboardEvent| {
        if is_keyboard_activation_key(&event.key()) {
            event.prevent_default();
            choose.call(event.shift_key());
        }
    });
    jsx! {
        <FocusRing offset={Offset::all(-2.0)}>
            <div role="button" tabIndex={0}
                className={cx![styles::gridItem, styles::gridItemGif, styles::gridItemGifPicker,
                    (is_focused, styles::gridItemFocused), (is_pending.get(), styles::gridItemFavoritePending)]}
                onClick={move |event: MouseEvent| choose.call(event.shift_key())} onKeyDown={key_down} onPointerEnter={enter}
                onPointerLeave={leave} style={coords.style()} data-grid-item={key} aria-label={label}
                data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item.click--2">
                <div className={cx![styles::gifMediaContainer, styles::gifMediaContainerPlaceholder]}
                    data-flx="channel.pickers.gif.gif-picker-grid-item.gif-media-container--3">{media}</div>
                <div className={styles::gridItemBackdrop}
                    data-flx="channel.pickers.gif.gif-picker-grid-item.grid-item-backdrop--2" />
                {favorite_button}
            </div>
        </FocusRing>
    }
}

/// Puts the GIF among the favorites, or among the saved media where those are kept there; or takes it out.
async fn toggle_favorite(gif: Rc<Gif>, favorite_url: Str) {
    let store = favorite_gif();
    if untracked(|| store.has_url(&favorite_url)) {
        remove_favorite_gif_by_url(&favorite_url);
        return;
    }
    if !untracked(|| store.save_gif_favorites_as_saved_media()) {
        add_favorite_gif_from_media(FavoriteGifFromMediaParams {
            url: favorite_url,
            proxy_url: Some(gif.proxy_src.clone()),
            width: Some(gif.width),
            height: Some(gif.height),
            media: gif.media.clone(),
            placeholder: gif.placeholder.clone(),
        });
        return;
    }
    if let Some(meme) = untracked(|| saved_meme(&gif)) {
        let _ = delete_favorite_meme(meme).await;
        return;
    }
    let provider = untracked(|| runtime_config().gif_provider());
    let slug = resolve_share_id(&provider, &gif.id, Some(&gif.slug), Some(&gif.url));
    let media = base::wire::EmbedMedia { url: gif.url.clone(), ..Default::default() };
    let name = derive_default_name_from_embed_media(&media, None);
    let params = FavoriteMemeFromUrl {
        url: gif.proxy_src.clone(),
        name: if name.is_empty() { gif.title.clone() } else { name },
        gif_provider: slug.is_some().then_some(provider),
        gif_slug: slug,
        media: Some(gif.media.clone()),
        ..Default::default()
    };
    let _ = create_favorite_meme_from_url(&params).await;
}

fn saved_meme(gif: &Gif) -> Option<base::Id> {
    let provider = runtime_config().gif_provider();
    let slug = resolve_share_id(&provider, &gif.id, Some(&gif.slug), Some(&gif.url));
    let found = find_favorite_meme_for_gif(&favorite_memes().memes(), Some(&provider), slug.as_deref(), Some(&gif.id));
    found.map(|meme| meme.id)
}

#[component]
fn FavoriteButton(gif: Rc<Gif>, favorite_url: Str, is_pending: State<bool>) -> Node {
    let pending = is_pending.get();
    let is_favorited = is_gif_favorite_active(
        favorite_gif().has_url(&favorite_url),
        saved_meme(&gif).is_some(),
        favorite_gif().save_gif_favorites_as_saved_media(),
    );
    let toggle = move |event: MouseEvent| {
        event.stop_propagation();
        if untracked(|| is_pending.get()) {
            return;
        }
        is_pending.set(untracked(|| favorite_gif().save_gif_favorites_as_saved_media()));
        let work = toggle_favorite(gif.clone(), favorite_url.clone());
        view::spawn(async move {
            work.await;
            is_pending.set(false);
        });
    };
    let label = if is_favorited { tr!("Remove from favourites") } else { tr!("Add to favourites") };
    let tip = if pending { tr!("Updating favourites…") } else { label.clone() };
    let icon = if pending {
        jsx! {
            <span className={styles::favoriteButtonSpinner} aria-hidden="true"
                data-flx="channel.pickers.gif.gif-picker-grid-item.favorite-button-spinner" />
        }
    } else {
        jsx! {
            <StarIcon size={rem_from_px(18.0)} weight={if is_favorited { Weight::Fill } else { Weight::Bold }}
                className={if is_favorited { styles::favoriteButtonActiveIcon } else { styles::favoriteButtonIcon }}
                data-flx="channel.pickers.gif.gif-picker-grid-item.favorite-button" />
        }
    };
    jsx! {
        <div className={styles::hoverActionButtons}
            data-flx="channel.pickers.gif.gif-picker-grid-item.hover-action-buttons">
            <Tooltip text={tip} position={TooltipPosition::Top}>
                <FocusRing offset={Offset::all(-2.0)}>
                    <button type="button" onMouseDown={|event: MouseEvent| if event.button() == 0 { event.prevent_default() }}
                        onClick={toggle} className={cx![styles::favoriteButton, (is_favorited, styles::favoriteButtonActive)]}
                        aria-label={label} aria-busy={if pending { "true" } else { "false" }}
                        aria-pressed={if is_favorited { "true" } else { "false" }} disabled={pending}
                        data-flx="channel.pickers.gif.gif-picker-grid-item.favorite-button.favorite-click">{icon}</button>
                </FocusRing>
            </Tooltip>
        </div>
    }
}
