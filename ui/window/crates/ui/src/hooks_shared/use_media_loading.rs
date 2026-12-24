// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useMediaLoading.ts
// Relay's core hands out pictures under addresses that never run out, so nothing here asks for a fresh one.

use crate::utils::image_cache_utils::{forget_image, forget_restored_image, has_image, remember_image, was_shown_before_restart};
use crate::utils::thumb_hash::decode_thumb_hash_data_url;
use view::prelude::*;
use web::{HtmlImageElement, HtmlVideoElement};

#[derive(Clone, PartialEq)]
struct Source {
    src: Str,
    enabled: bool,
    cached: bool,
    loaded: bool,
    error: bool,
}

impl Source {
    fn new(src: &Str, enabled: bool, cached: bool) -> Self {
        Self { src: src.clone(), enabled, cached, loaded: cached, error: false }
    }
}

#[derive(Clone, PartialEq)]
pub struct MediaLoading {
    pub loaded: bool,
    pub error: bool,
    pub cached: bool,
    pub cached_on_mount: bool,
    pub thumb_hash_url: Option<Str>,
    pub media: Ref<Option<web::Element>>,
    pub on_load: Callback<AnyEvent>,
    pub on_error: Callback<AnyEvent>,
}

enum Status {
    Loaded,
    Error,
    Pending,
}

fn status(element: &web::Element) -> Status {
    if let Some(image) = element.dyn_ref::<HtmlImageElement>() {
        return match () {
            _ if image.current_src().is_empty() && image.src().is_empty() || !image.complete() => Status::Pending,
            _ if image.natural_width() > 0 => Status::Loaded,
            _ => Status::Error,
        };
    }
    match element.dyn_ref::<HtmlVideoElement>() {
        Some(video) if video.error().is_some() => Status::Error,
        Some(video) if video.ready_state() >= 2 => Status::Loaded,
        _ => Status::Pending,
    }
}

fn matches_source(element: &web::Element, src: &str) -> bool {
    if src.is_empty() {
        return false;
    }
    let base = element.owner_document().and_then(|document| document.base_uri().ok().flatten()).unwrap_or_default();
    let full = |value: &str| web::Url::new_with_base(value, &base).map_or_else(|_| value.to_owned(), |url| url.href());
    let wanted = full(src);
    let same = |value: &str| value == src || full(value) == wanted;
    let own = element.get_attribute("src");
    let (now, current) = if let Some(image) = element.dyn_ref::<HtmlImageElement>() {
        (image.src(), image.current_src())
    } else if let Some(video) = element.dyn_ref::<HtmlVideoElement>() {
        (video.src(), video.current_src())
    } else {
        Default::default()
    };
    own.as_deref().is_none_or(same)
        && (now.is_empty() || same(&now))
        && (current.is_empty() || same(&current))
        && (own.is_some() || !now.is_empty() || !current.is_empty())
}

fn remember(src: &str, element: &web::Element) {
    if let Some(image) = element.dyn_ref::<HtmlImageElement>() {
        remember_image(src, image);
    }
}

/// How far the picture or video of an element is; `media` goes into its `ref`, the two handlers into
/// `onLoad` and `onError`. The element gets `src` only while `enabled`.
pub fn use_media_loading(src: Str, placeholder: Option<&Str>, enabled: bool) -> MediaLoading {
    let media = use_ref(|| None::<web::Element>);
    let enabled = enabled && !src.is_empty();
    let known = enabled && (has_image(&src) || was_shown_before_restart(&src));
    let committed = use_ref(|| (src.clone(), enabled));
    let at_mount = use_state(|| Source::new(&src, enabled, known)).get();
    let state = use_state(|| Source::new(&src, enabled, known));
    let current = Some(state.get()).filter(|state| state.src == src && state.enabled == enabled);
    let current = current.unwrap_or_else(|| Source::new(&src, enabled, known));
    let thumb_hash_url = use_memo(placeholder.cloned(), || placeholder.and_then(|text| decode_thumb_hash_data_url(text)));
    use_layout_effect(
        (enabled, src.clone()),
        with!((src) move || {
            committed.set((src.clone(), enabled));
            if !enabled {
                state.set(Source::new(&src, enabled, false));
                return;
            }
            if let Some(element) = media.get().filter(|element| matches_source(element, &src)) {
                match status(&element) {
                    Status::Loaded => {
                        remember(&src, &element);
                        state.set(Source::new(&src, enabled, true));
                        return;
                    }
                    Status::Error => {
                        forget_image(&src);
                        forget_restored_image(&src);
                        state.set(Source { error: true, ..Source::new(&src, enabled, false) });
                        return;
                    }
                    Status::Pending => {}
                }
            }
            state.set(Source::new(&src, enabled, has_image(&src) || was_shown_before_restart(&src)));
        }),
    );
    let is_mine = with!((src) move |event: &AnyEvent| {
        let element = event.current_target();
        let mine = committed.with(|committed| committed.0 == *src && committed.1 == enabled)
            && media.get().as_ref() == Some(&element)
            && matches_source(&element, &src);
        mine.then_some(element)
    });
    let on_load = use_callback((enabled, src.clone()), with!((src, is_mine) move |event: AnyEvent| {
        if let Some(element) = is_mine(&event) {
            remember(&src, &element);
            state.set(Source::new(&src, enabled, true));
        }
    }));
    let on_error = use_callback((enabled, src.clone()), with!((src) move |event: AnyEvent| {
        if is_mine(&event).is_none() {
            return;
        }
        forget_image(&src);
        forget_restored_image(&src);
        let now = state.get();
        if now.src == *src && now.enabled == enabled && now.loaded {
            state.set(Source { cached: false, ..now });
        } else {
            state.set(Source { error: true, ..Source::new(&src, enabled, false) });
        }
    }));
    MediaLoading {
        loaded: current.loaded,
        error: current.error,
        cached: current.cached,
        cached_on_mount: at_mount.src == src && at_mount.enabled == enabled && at_mount.cached,
        thumb_hash_url,
        media,
        on_load,
        on_error,
    }
}
