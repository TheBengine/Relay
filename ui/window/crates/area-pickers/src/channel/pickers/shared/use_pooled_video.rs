// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/shared/usePooledVideo.ts
// and fluxer_app/src/features/voice/hooks/useWindowFocusVideoControl.ts

use super::gif_video_pool::{Pool, PooledVideo};
use shared::messaging::attachment_urls;
use shared::use_animated_media_playback::{
    get_animated_media_playback_allowed, subscribe_animated_media_playback_change,
};
use std::rc::Rc;
use ui_base::scroller::ScrollerHandle;
use view::prelude::*;
use web::HtmlMediaElement;

pub struct PooledVideoOptions {
    /// `None`: no video now.
    pub src: Option<Str>,
    pub container: Ref<Option<HtmlElement>>,
    pub pool: Pool,
    /// Seconds.
    pub playback_start_time: Option<f64>,
}

/// Plays a video in `container` as long as there is a `src`.
pub fn use_pooled_video(options: PooledVideoOptions) {
    let PooledVideoOptions { src, container, pool, playback_start_time } = options;
    let src = src.filter(|src| !src.is_empty());
    let shown = use_ref(|| None::<Rc<PooledVideo>>);
    use_effect(
        (src.clone(), pool.clone()),
        with!((src, pool) move || {
            let (src, container) = (src?, container.get()?);
            let video = pool.take_element()?;
            shown.set(Some(video.clone()));
            video.element.set_autoplay(false);
            video.element.set_preload("auto");
            let refresh = with!((src) move |_: web::Event| {
                let src = src.clone();
                view::spawn(async move { drop(attachment_urls::refresh(&src).await) });
            });
            let on_error = Listener::new(&video.element, "error", refresh);
            video.element.set_src(&src);
            let _ = container.append_child(&video.element);
            pool.register_active(&video);
            Some(move || {
                drop(on_error);
                pool.return_element(video);
                shown.set(None);
            })
        }),
    );
    use_effect((src, pool.clone(), playback_start_time), move || {
        let video = shown.get()?;
        let is_paused = pool.is_globally_paused();
        video.element.set_autoplay(playback_start_time.is_none() && !is_paused);
        if is_paused {
            return None;
        }
        let seek_target = playback_start_time.filter(|time| *time > 0.0);
        let play = with!((video) move || {
            if let Some(target) = seek_target {
                let duration = Some(video.element.duration()).filter(|duration| duration.is_finite() && *duration > 0.0);
                video.element.set_current_time(duration.map_or(target, |duration| target.min((duration - 0.05).max(0.0))));
            }
            video.safe_play();
        });
        if seek_target.is_some() && video.element.ready_state() < HtmlMediaElement::HAVE_METADATA {
            return Some(Listener::new(&video.element, "loadedmetadata", move |_: web::Event| play()));
        }
        play();
        None
    });
}

/// Videos stand still while the window is not in front; the focus leaves the tiles then.
pub fn use_window_focus_video_control(scroller: ScrollerHandle, pool: Pool) {
    use_effect((), move || {
        let update = move || if get_animated_media_playback_allowed() { pool.resume_all() } else { pool.pause_all() };
        update();
        let unsubscribe = subscribe_animated_media_playback_change(Callback::new(with!((update) move |()| update())));
        let on_blur = Listener::new(&dom::window(), "blur", move |_: web::Event| {
            let active = dom::document().active_element().and_then(|active| active.dyn_into::<HtmlElement>().ok());
            if let (Some(node), Some(active)) = (scroller.viewport(), active) {
                if node.contains(Some(&active)) {
                    let scroll_top = node.scroll_top();
                    let _ = active.blur();
                    node.set_scroll_top(scroll_top);
                }
            }
            update();
        });
        move || {
            unsubscribe();
            drop(on_blur);
        }
    });
}
