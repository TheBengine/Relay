// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/useVoiceCallAppFullscreen.ts and ui/utils/FullscreenUtils.ts

use crate::state::voice_call_fullscreen::voice_call_fullscreen;
use host::log::Logger;
use ui_base::overlay::portal_host::set_active_portal_host;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;

const LOGGER: Logger = Logger::new("useVoiceCallAppFullscreen");
const VOICE_CALL_FULLSCREEN_ATTR: &str = "data-voice-call-fullscreen";

type ElementBox = Ref<Option<HtmlElement>>;

fn mark(is_on: bool) {
    let Some(root) = dom::document().document_element() else { return };
    let _ = if is_on { root.set_attribute(VOICE_CALL_FULLSCREEN_ATTR, "true") } else { root.remove_attribute(VOICE_CALL_FULLSCREEN_ATTR) };
}
pub fn fullscreen_element() -> Option<web::Element> {
    dom::document().fullscreen_element()
}
fn is_container(element: Option<&web::Element>, container: ElementBox) -> bool {
    container.get().is_some_and(|container| element == Some(container.as_ref()))
}

/// `requestFullscreen` as a promise, which web-sys hides.
async fn request(container: &HtmlElement) -> Result<(), JsValue> {
    let method: js_sys::Function = js_sys::Reflect::get(container, &"requestFullscreen".into())?.dyn_into()?;
    let answer = method.call0(container)?;
    if let Ok(answer) = answer.dyn_into::<js_sys::Promise>() {
        JsFuture::from(answer).await?;
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
pub struct CallFullscreen {
    pub is_fullscreen: bool,
    pub is_supported: bool,
    pub enter: Callback,
    pub toggle: Callback,
}

/// The call over the whole screen.
pub fn use_voice_call_app_fullscreen(container: ElementBox) -> CallFullscreen {
    let is_fullscreen = use_state(|| false);
    let is_supported = use_state(|| dom::document().fullscreen_enabled()).get();
    let was_asked_here = use_ref(|| false);
    use_effect((), move || {
        let changed = move || {
            let element = fullscreen_element();
            let is_own = was_asked_here.get() && is_container(element.as_ref(), container);
            if element.is_none() {
                was_asked_here.set(false);
            }
            is_fullscreen.set(is_own);
            if !is_own {
                mark(false);
            }
        };
        changed();
        Listener::new(&dom::document(), "fullscreenchange", move |_: web::Event| changed())
    });
    let enter = use_callback((), move |()| {
        let Some(element) = container.get().filter(|_| dom::document().fullscreen_enabled()) else { return };
        if was_asked_here.get() && is_container(fullscreen_element().as_ref(), container) {
            is_fullscreen.set(true);
            return;
        }
        was_asked_here.set(true);
        view::spawn(async move {
            match request(&element).await {
                Ok(()) => {
                    mark(true);
                    is_fullscreen.set(true);
                }
                Err(error) => {
                    was_asked_here.set(false);
                    mark(false);
                    LOGGER.error(format!("Failed to enter voice call view fullscreen: {error:?}"));
                }
            }
        });
    });
    let toggle = use_callback((), with!((enter) move |()| {
        if !rx::untracked(|| is_fullscreen.get()) {
            enter.run();
            return;
        }
        if fullscreen_element().is_some() {
            dom::document().exit_fullscreen();
        }
        is_fullscreen.set(false);
    }));
    use_effect((), move || move || {
        if was_asked_here.get() && fullscreen_element().is_some() && is_container(fullscreen_element().as_ref(), container) {
            dom::document().exit_fullscreen();
        }
    });
    CallFullscreen { is_fullscreen: is_fullscreen.get(), is_supported, enter, toggle }
}

/// Menus and windows go into the full screen, or nobody would see them.
pub fn use_voice_call_fullscreen_portal_host(active: bool, host: Option<HtmlElement>) {
    use_effect((active, host.clone()), move || {
        let host = host.filter(|_| active)?;
        set_active_portal_host(Some(host));
        Some(|| set_active_portal_host(None))
    });
}

#[derive(Clone, PartialEq)]
pub struct FullscreenViewState {
    /// Counts the wishes for full screen while the view is open.
    pub request: Option<u32>,
    pub open: Callback,
    pub close: Callback,
}

/// The view of a call that fills the page, one for the whole window.
pub fn use_voice_call_fullscreen_view_state(active: bool, scope: Str) -> FullscreenViewState {
    let store = voice_call_fullscreen();
    let is_shown = store.is_scope_active(&scope);
    let open = use_callback((active, scope.clone()), with!((scope) move |()| {
        if active {
            store.open(&scope);
        }
    }));
    let close = use_callback(scope.clone(), with!((scope) move |()| {
        let was_active = rx::untracked(|| store.is_scope_active(&scope));
        store.close(Some(&scope));
        if was_active && fullscreen_element().is_some() {
            dom::document().exit_fullscreen();
        }
    }));
    use_effect(scope.clone(), with!((scope) move || {
        store.mount_scope(&scope);
        move || {
            store.unmount_scope(&scope);
            view::next_frame(move || {
                if !rx::untracked(|| store.has_mounted_scope(&scope)) {
                    store.close(Some(&scope));
                }
            });
        }
    }));
    use_effect((active, scope.clone()), with!((scope) move || {
        if !active {
            store.close(Some(&scope));
        }
    }));
    use_effect((is_shown, scope.clone()), move || {
        is_shown.then(|| {
            Listener::new(&dom::document(), "fullscreenchange", move |_: web::Event| {
                if fullscreen_element().is_none() {
                    store.close(Some(&scope));
                }
            })
        })
    });
    FullscreenViewState { request: is_shown.then(|| store.fullscreen_request_nonce()), open, close }
}
