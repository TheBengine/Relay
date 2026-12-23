// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useAnimatedImageUrl.ts

use super::use_should_animate::{use_should_animate, ShouldAnimateKind};
use super::use_hover::use_hover;
use crate::user_settings;
use ui::utils::image_cache_utils::{has_image, load_image};
use view::prelude::*;

pub struct AnimatedImageUrl {
    /// For the element over which the picture starts to move; `None` when it never does.
    pub hover_ref: Option<Callback<Option<web::Element>>>,
    pub image_url: Option<Str>,
    pub should_animate: bool,
    pub show_gif_indicator: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Idle,
    Loading,
    Loaded,
    Failed,
}
#[derive(Clone, PartialEq)]
struct LoadState {
    url: Option<Str>,
    status: Status,
}

pub fn use_animated_image_url(
    static_url: Option<Str>,
    animated_url: Option<Str>,
    kind: ShouldAnimateKind,
    is_animated: Option<bool>,
    is_focused: bool,
) -> AnimatedImageUrl {
    let (hover_ref, is_hovering) = use_hover();
    let has_animated_url = animated_url.as_ref().is_some_and(|url| !url.is_empty()) && animated_url != static_url;
    let is_animatable = is_animated.unwrap_or(has_animated_url);
    let should_animate =
        use_should_animate(kind, is_animatable, is_animatable && is_hovering, is_animatable && is_focused);
    let autoplays_without_interaction = use_should_animate(kind, is_animatable, false, false);
    let gif_auto_play_enabled = kind == ShouldAnimateKind::Gif && user_settings().get_gif_auto_play();
    let animated_url_cached = animated_url.as_ref().is_some_and(|url| has_image(url));
    let load_state = use_state(|| LoadState {
        url: animated_url.clone(),
        status: if animated_url_cached { Status::Loaded } else { Status::Idle },
    });
    // Always the newest, as the ref beside the state in the source.
    let current = move || untracked(|| load_state.get());
    use_effect(
        animated_url.clone(),
        with!((animated_url) move || {
            if current().url != animated_url {
                load_state.set(LoadState { url: animated_url, status: Status::Idle });
            }
        }),
    );
    use_effect(
        (animated_url.clone(), animated_url_cached),
        with!((animated_url) move || {
            if animated_url_cached {
                load_state.set(LoadState { url: animated_url, status: Status::Loaded });
            }
        }),
    );
    use_effect(
        (animated_url.clone(), animated_url_cached, should_animate),
        with!((animated_url) move || {
            let url = animated_url.filter(|_| should_animate && !animated_url_cached)?;
            let known = current();
            if known.url.as_ref() == Some(&url) && known.status != Status::Idle {
                return None;
            }
            let becomes = with!((url) move |status| load_state.set(LoadState { url: Some(url.clone()), status }));
            becomes(Status::Loading);
            Some(load_image(&url, with!((becomes) move || becomes(Status::Loaded)), move || becomes(Status::Failed)))
        }),
    );
    use_effect(
        (animated_url.clone(), should_animate),
        with!((animated_url) move || {
            if !should_animate && matches!(current().status, Status::Failed | Status::Loading) {
                load_state.set(LoadState { url: animated_url, status: Status::Idle });
            }
        }),
    );
    let shown = load_state.get();
    let is_shown = |status| shown.url == animated_url && shown.status == status;
    let animated_source_ready = should_animate && animated_url.is_some() && is_shown(Status::Loaded);
    let skips_static_first_paint = autoplays_without_interaction && !is_shown(Status::Failed);
    let shows_animated = animated_source_ready || skips_static_first_paint;
    AnimatedImageUrl {
        hover_ref: is_animatable.then_some(hover_ref),
        image_url: animated_url.filter(|_| shows_animated).or(static_url),
        should_animate,
        show_gif_indicator: kind == ShouldAnimateKind::Gif && is_animatable && !gif_auto_play_enabled && !should_animate,
    }
}
