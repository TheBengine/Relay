// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useAnimatedMediaPlayback.ts

use std::cell::{Cell, RefCell};
use ui_base::utils::window_focus_interaction_guard::{is_unfocused_fully_interactive, on_window_hover_controls_change};
use view::prelude::*;
use wasm_bindgen::closure::Closure;
use view::MutationWatch;

struct GlobalListeners {
    _listeners: [Listener; 4],
    _classes: MutationWatch,
}

thread_local! {
    static LISTENERS: RefCell<Vec<(u32, Callback)>> = const { RefCell::new(Vec::new()) };
    static GLOBAL: RefCell<Option<GlobalListeners>> = const { RefCell::new(None) };
    static LAST_ALLOWED: Cell<bool> = const { Cell::new(true) };
    static NEXT: Cell<u32> = const { Cell::new(0) };
    static IGNORE: Closure<dyn FnMut(JsValue)> = Closure::new(|_| ());
}

/// Moving pictures stand still while the window is hidden or not in front.
pub fn get_animated_media_playback_allowed() -> bool {
    let document = dom::document();
    !document.hidden() && (document.has_focus().unwrap_or(true) || is_unfocused_fully_interactive())
}

fn notify_if_playback_changed() {
    let next_allowed = get_animated_media_playback_allowed();
    if LAST_ALLOWED.replace(next_allowed) == next_allowed {
        return;
    }
    let listeners = LISTENERS.with_borrow(|all| all.clone());
    listeners.iter().for_each(|(_, listener)| listener.run());
}

fn install_global_listeners() {
    if GLOBAL.with_borrow(Option::is_some) {
        return;
    }
    LAST_ALLOWED.set(get_animated_media_playback_allowed());
    let (window, document) = (dom::window(), dom::document());
    let changed = |_: web::Event| notify_if_playback_changed();
    let listeners = [
        Listener::new(&window, "focus", changed),
        Listener::new(&window, "blur", changed),
        on_window_hover_controls_change(notify_if_playback_changed),
        Listener::new(&document, "visibilitychange", changed),
    ];
    let Some(root) = document.document_element() else { return };
    let options = web::MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_filter(&js_sys::Array::of1(&"class".into()));
    let classes = MutationWatch::new(&root, &options, |_| notify_if_playback_changed());
    GLOBAL.set(Some(GlobalListeners { _listeners: listeners, _classes: classes }));
}

/// Tells until what it answers is called.
pub fn subscribe_animated_media_playback_change(listener: Callback) -> impl FnOnce() {
    install_global_listeners();
    let id = NEXT.replace(NEXT.get().wrapping_add(1));
    LISTENERS.with_borrow_mut(|all| all.push((id, listener)));
    move || {
        let is_last = LISTENERS.with_borrow_mut(|all| {
            all.retain(|(known, _)| *known != id);
            all.is_empty()
        });
        if is_last {
            // Maybe one of them is telling right now.
            let global = GLOBAL.take();
            view::queue_microtask(move || drop(global));
        }
    }
}

/// Not `enabled`: allowed, whatever the window does.
pub fn use_animated_media_playback_allowed(enabled: bool, is_animated: bool) -> bool {
    let live = enabled && is_animated;
    let allowed = use_state(|| live && get_animated_media_playback_allowed());
    use_effect(live, move || {
        live.then(|| {
            let read = move || allowed.set(get_animated_media_playback_allowed());
            let unsubscribe = subscribe_animated_media_playback_change(Callback::new(move |()| read()));
            read();
            unsubscribe
        })
    });
    if live {
        allowed.get()
    } else {
        is_animated
    }
}

pub fn use_animated_media_video_playback(
    video: Ref<Option<web::HtmlVideoElement>>,
    enabled: bool,
    should_play: bool,
    is_animated: bool,
) -> bool {
    let playback_allowed = use_animated_media_playback_allowed(true, is_animated);
    use_effect((enabled, playback_allowed, should_play, video), move || {
        let Some(video) = video.get() else { return };
        let play_allowed = enabled && should_play && playback_allowed;
        video.set_autoplay(play_allowed);
        if play_allowed {
            if let Ok(playing) = video.play() {
                IGNORE.with(|ignore| drop(playing.catch(ignore)));
            }
        } else {
            let _ = video.pause();
        }
    });
    playback_allowed
}
