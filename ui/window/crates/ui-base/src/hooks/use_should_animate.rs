// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useShouldAnimate.ts, useAnimatedMediaPlayback.ts and useSaveData.ts

use crate::accessibility::{accessibility, motion_preferences, AnimatedMediaKind, StickerAnimation};
use crate::utils::js::strings;
use crate::utils::window_focus_interaction_guard::{is_unfocused_fully_interactive, on_window_hover_controls_change};
use view::prelude::*;
use view::web::{Event, HtmlVideoElement};
use view::MutationWatch;

rx::store!(fn playback() -> Playback = Playback::new(););

/// Kept up to date from the first time somebody asks, for as long as the page lives.
struct Playback {
    allowed: Obs<bool>,
    save_data: Obs<bool>,
}

fn is_allowed_now() -> bool {
    let document = dom::document();
    !document.hidden() && (document.has_focus().unwrap_or(true) || is_unfocused_fully_interactive())
}

fn connection() -> Option<web::EventTarget> {
    let connection = js_sys::Reflect::get(&dom::window().navigator(), &"connection".into()).ok()?;
    connection.is_object().then(|| connection.unchecked_into())
}

fn save_data_now() -> bool {
    connection().is_some_and(|connection| js_sys::Reflect::get(&connection, &"saveData".into()) == Ok(JsValue::TRUE))
}

impl Playback {
    fn new() -> Self {
        let update = || playback().allowed.set(is_allowed_now());
        let on = move |target: &web::EventTarget, kind| Listener::new(target, kind, move |_: Event| update()).forever();
        on(&dom::window(), "focus");
        on(&dom::window(), "blur");
        on(&dom::document(), "visibilitychange");
        on_window_hover_controls_change(update).forever();
        if let Some(root) = dom::document().document_element() {
            let init = web::MutationObserverInit::new();
            init.set_attributes(true);
            init.set_attribute_filter(&strings(&["class"]));
            std::mem::forget(MutationWatch::new(&root, &init, move |_| update()));
        }
        if let Some(connection) = connection() {
            Listener::new(&connection, "change", |_: Event| playback().save_data.set(save_data_now())).forever();
        }
        Self { allowed: Obs::new(is_allowed_now()), save_data: Obs::new(save_data_now()) }
    }
}

/// `getAnimatedMediaPlaybackAllowed()`: pictures stand still while the window is in the background. Can be followed.
pub fn animated_media_playback_allowed() -> bool {
    playback().allowed.get()
}

/// `useAnimatedMediaPlaybackAllowed({enabled, isAnimated})`. Not `enabled` counts as allowed.
pub fn use_animated_media_playback_allowed(enabled: bool, is_animated: bool) -> bool {
    is_animated && (!enabled || animated_media_playback_allowed())
}

pub fn use_save_data() -> bool {
    playback().save_data.get()
}

/// Plays or stops a silent video that stands for a moving picture.
pub fn use_animated_media_video_playback(
    video: Ref<Option<HtmlVideoElement>>,
    enabled: bool,
    should_play: bool,
    is_animated: bool,
) -> bool {
    let allowed = use_animated_media_playback_allowed(true, is_animated);
    use_effect((enabled, allowed, should_play), move || {
        let Some(video) = video.get() else { return };
        let play = enabled && should_play && allowed;
        video.set_autoplay(play);
        if !play {
            let _ = video.pause();
        } else if let Ok(started) = video.play() {
            view::spawn(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(started).await;
            });
        }
    });
    allowed
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShouldAnimateKind {
    Avatar,
    Emoji,
    Sticker,
    Gif,
    GuildIcon,
    Banner,
    CustomStatusEmoji,
}

enum Allowance {
    Always,
    OnInteraction,
    Never,
}

/// Whether a picture moves now. `is_interacting`: the pointer is over it or it has the focus.
/// `use_should_animate(ShouldAnimateKind::Avatar, user.has_animated_avatar(), is_hovering)`
pub fn use_should_animate(kind: ShouldAnimateKind, is_animated: bool, is_interacting: bool) -> bool {
    use ShouldAnimateKind::*;
    if !use_animated_media_playback_allowed(true, is_animated) || use_save_data() {
        return false;
    }
    let settings = motion_preferences();
    let always = |yes: bool| if yes { Allowance::Always } else { Allowance::OnInteraction };
    let (allowance, media) = match kind {
        Emoji => (always(settings.effective_animate_emoji()), Some(AnimatedMediaKind::Emoji)),
        Gif => (always(settings.effective_gif_auto_play()), Some(AnimatedMediaKind::Gif)),
        Sticker => {
            let allowance = match settings.effective_animate_stickers() {
                StickerAnimation::AlwaysAnimate => Allowance::Always,
                StickerAnimation::NeverAnimate => Allowance::Never,
                StickerAnimation::AnimateOnInteraction => Allowance::OnInteraction,
            };
            (allowance, Some(AnimatedMediaKind::Sticker))
        }
        Avatar | GuildIcon | Banner | CustomStatusEmoji => (Allowance::OnInteraction, None),
    };
    let kept = media.is_some_and(|media| accessibility().is_animation_kept_under_reduced_motion(media));
    match allowance {
        Allowance::Never => false,
        Allowance::Always if kept || !accessibility().use_reduced_motion() => true,
        _ => is_interacting,
    }
}
