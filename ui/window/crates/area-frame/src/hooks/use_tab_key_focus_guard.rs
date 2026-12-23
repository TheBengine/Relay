// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useTabKeyFocusGuard.ts

use view::prelude::*;

const TAB_KEY_RECENCY_THRESHOLD_MS: f64 = 100.0;

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |clock| clock.now())
}

/// For `onFocus` of what only the Tab key should reach: any other focus is given back.
pub fn use_tab_key_focus_guard() -> impl Fn(FocusEvent) + Clone + 'static {
    let last_tab_key_at = use_ref(|| 0.0);
    use_effect((), move || {
        Listener::with(&dom::document(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if event.key() == "Tab" {
                last_tab_key_at.set(now());
            }
        })
    });
    move |event: FocusEvent| {
        if now() - last_tab_key_at.get() > TAB_KEY_RECENCY_THRESHOLD_MS {
            let _ = event.current_target().unchecked_ref::<HtmlElement>().blur();
        }
    }
}
