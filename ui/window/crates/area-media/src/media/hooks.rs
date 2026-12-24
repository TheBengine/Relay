// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMediaFavorite.tsx, useMediaViewerHoverWarm.ts,
// useOpenInBrowserOnMiddleClick.ts, channel/components/embeds/media/MediaButtonUtils.ts, MediaOverlayFit.ts
// and GifViewportGate.ts

use crate::messaging::file_download_utils::is_media_download_hidden;
use crate::messaging::media_viewer_item_utils::{build_viewer_media_url, is_viewer_image_item, MediaKind, MediaViewerItem};
use crate::place::MediaPlace;
use shared::use_save_data::use_save_data;
use state::slots::{self, FavoriteGifMedia, MediaFavorite};
use ui::accessibility::accessibility;
use ui::utils::dimension_utils::MediaDimensions;
use ui::utils::image_cache_utils::{has_image, warm_image};
use view::prelude::*;

const WARM_DELAY_MS: i32 = 220;
const MIDDLE_MOUSE_BUTTON: i16 = 1;
const MIN_WIDTH_FOR_OVERLAYS: f64 = 110.0;
const MIN_HEIGHT_FOR_OVERLAYS: f64 = 50.0;

/// Whether buttons fit onto a picture of this size.
pub fn should_show_overlays(rendered: Option<MediaDimensions>) -> bool {
    rendered.is_none_or(|size| size.width >= MIN_WIDTH_FOR_OVERLAYS && size.height >= MIN_HEIGHT_FOR_OVERLAYS)
}

/// `getMediaButtonVisibility`: the star and the arrow. Relay never offers to delete one of several files.
pub fn media_button_visibility(can_favorite: bool, place: &MediaPlace, kind: MediaKind) -> (bool, bool) {
    let channel = place.channel_id().filter(|_| !place.is_preview);
    (
        accessibility().show_media_favorite_button() && can_favorite,
        accessibility().show_media_download_button() && !is_media_download_hidden(channel, kind),
    )
}

#[derive(Clone, PartialEq)]
pub struct Favorite {
    pub is_favorited: bool,
    pub can_favorite: bool,
    pub toggle: Callback<MouseEvent>,
    /// The same without a click to stop.
    pub flip: Callback,
}

pub fn use_media_favorite(place: &MediaPlace, name: Str, alt: Option<Str>, gif: Option<FavoriteGifMedia>) -> Favorite {
    let media = MediaFavorite {
        channel_id: place.channel_id(),
        message_id: place.message_id(),
        attachment_id: place.attachment_id,
        embed_index: place.embed_index,
        default_name: name,
        default_alt_text: alt,
        content_hash: place.content_hash.clone(),
        gif,
    };
    let can_favorite = place.message.is_some() && (place.attachment_id.is_some() || place.embed_index.is_some());
    let is_favorited = slots::MEDIA_IS_FAVORITE.is_filled() && slots::MEDIA_IS_FAVORITE.call(media.clone());
    let flip = Callback::new(move |()| {
        if can_favorite {
            slots::TOGGLE_MEDIA_FAVORITE.call(media.clone());
        }
    });
    let told = flip.clone();
    let toggle = Callback::new(move |event: MouseEvent| {
        event.stop_propagation();
        told.run();
    });
    Favorite { is_favorited, can_favorite, toggle, flip }
}

fn viewer_warm_url(item: &MediaViewerItem, allow_animated: bool) -> Option<Str> {
    let moves = item.animated || item.kind == MediaKind::Gif;
    if item.src.is_empty() || item.src.starts_with("blob:") || !is_viewer_image_item(item) || (moves && !allow_animated) {
        return None;
    }
    Some(build_viewer_media_url(item)).filter(|url| !url.is_empty() && !has_image(url))
}

/// Fetches the large picture when the pointer rests on the small one: what to do on entering and on leaving.
pub fn use_media_viewer_hover_warm(item: Option<MediaViewerItem>, allow_animated: bool, enabled: bool) -> (Callback, Callback) {
    let save_data = use_save_data();
    let timer = use_ref(|| None::<Timer>);
    let src = item.as_ref().map(|item| item.src.clone());
    use_effect((allow_animated, enabled, src, save_data), move || move || timer.set(None));
    let enter = Callback::new(move |()| {
        let Some(item) = item.clone().filter(|_| enabled) else { return };
        timer.set(Some(Timer::after(WARM_DELAY_MS, move || {
            if let Some(url) = viewer_warm_url(&item, allow_animated).filter(|_| !save_data) {
                warm_image(&url);
            }
        })));
    });
    (enter, use_callback((), move |()| timer.set(None)))
}

/// `openExternalUrlWithWarning`
pub fn open_external_url_with_warning(url: &Str) {
    let is_trusted = web_sys::Url::new(url).is_ok_and(|url| state::trusted_domain().is_trusted_domain(&url.hostname()));
    if !is_trusted && slots::WARN_OF_LINK.is_filled() {
        slots::WARN_OF_LINK.call(url.clone());
    } else {
        markdown::open_external_url(url);
    }
}

/// For `onAuxClick`: the wheel button opens the picture in the browser.
pub fn open_in_browser_on_middle_click(url: Str, enabled: bool) -> Callback<MouseEvent> {
    Callback::new(move |event: MouseEvent| {
        if enabled && event.button() == MIDDLE_MOUSE_BUTTON && !url.is_empty() {
            event.prevent_default();
            event.stop_propagation();
            open_external_url_with_warning(&url);
        }
    })
}

/// `isKeyboardActivationKey`
pub fn is_activation(event: &KeyboardEvent) -> bool {
    ui_base::utils::keyboard_utils::is_keyboard_activation_key(&event.key())
}
