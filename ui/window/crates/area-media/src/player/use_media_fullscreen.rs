// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useMediaFullscreen.ts and useMediaPiP.ts, for Chromium

use view::prelude::*;
use view::web::HtmlMediaElement;
use wasm_bindgen_futures::JsFuture;

/// Whether the element fills the screen, whether it could, and what changes it.
pub fn use_media_fullscreen(container: Ref<Option<HtmlElement>>) -> (bool, bool, Callback) {
    let is_fullscreen = use_state(|| false);
    let claimed = use_ref(|| None::<web::Element>);
    use_effect((), move || {
        Listener::new(&dom::document(), "fullscreenchange", move |_: web::Event| {
            let shown = dom::document().fullscreen_element();
            let own = shown.filter(|shown| container.get().is_some_and(|own| *shown == *own.unchecked_ref::<web::Element>()));
            is_fullscreen.set(own.is_some());
            claimed.set(own);
        })
    });
    use_effect((), move || move || {
        let claimed = claimed.take();
        if claimed.is_some() && dom::document().fullscreen_element() == claimed {
            dom::document().exit_fullscreen();
        }
    });
    let toggle = use_callback((), move |()| {
        if rx::untracked(|| is_fullscreen.get()) {
            if dom::document().fullscreen_element().is_some() {
                dom::document().exit_fullscreen();
            }
        } else if let Some(container) = container.get().filter(|_| dom::document().fullscreen_enabled()) {
            let _ = container.request_fullscreen();
        }
    });
    (is_fullscreen.get(), dom::document().fullscreen_enabled(), toggle)
}

fn read(of: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}
/// `of[name]()`; what goes wrong is not told.
fn ask(of: &JsValue, name: &str) {
    let Ok(method) = read(of, name).dyn_into::<js_sys::Function>() else { return };
    if let Some(answer) = method.call0(of).ok().and_then(|answer| answer.dyn_into::<js_sys::Promise>().ok()) {
        view::spawn(async move { drop(JsFuture::from(answer).await) });
    }
}

/// Whether the video stands in a small window of its own, whether it could, and what changes it.
pub fn use_media_pip(video: Ref<Option<HtmlMediaElement>>) -> (bool, bool, Callback) {
    let is_pip = use_state(|| false);
    let is_supported = use_state(|| read(&dom::document(), "pictureInPictureEnabled").is_truthy()).get();
    use_effect((), move || {
        let video = video.get()?;
        let listeners = [
            Listener::new(&video, "enterpictureinpicture", move |_: web::Event| is_pip.set(true)),
            Listener::new(&video, "leavepictureinpicture", move |_: web::Event| is_pip.set(false)),
        ];
        if read(&dom::document(), "pictureInPictureElement") == *video.unchecked_ref::<JsValue>() {
            is_pip.set(true);
        }
        Some(Cleanup::new(move || drop(listeners)))
    });
    let toggle = use_callback((), move |()| {
        if rx::untracked(|| is_pip.get()) {
            if read(&dom::document(), "pictureInPictureElement").is_truthy() {
                ask(&dom::document(), "exitPictureInPicture");
            }
        } else if let Some(video) = video.get().filter(|_| is_supported) {
            ask(&video, "requestPictureInPicture");
        }
    });
    (is_pip.get(), is_supported, toggle)
}
