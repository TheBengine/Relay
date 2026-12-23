// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/KeyboardModeListener.ts

use super::jump_sections::install_jump_section_focus_memory;
use crate::focus_ring::set_rings_enabled;
use crate::state::keyboard_mode::keyboard_mode;
use crate::utils::editable_element::{is_editable_element, is_message_box, CHANNEL_TEXTAREA_SELECTOR};
use crate::utils::js::now;
use crate::utils::pointer_activation_focus::{
    activatable_focus_target, defocus_on_focus_target_click, record_pointer_activation_focus_target,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;

const FOCUS_TRAPPING_OVERLAYS: &str = "[role=\"dialog\"],[role=\"alertdialog\"],[role=\"menu\"],[role=\"listbox\"],\
    [data-floating-ui-portal],[data-popouts-root],[data-rsbs-overlay]";
const TEXT_CARET_KEYS: [&str; 6] = ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"];
const REFOCUS_THRESHOLD_MS: f64 = 100.0;
/// `Routes` that belong to signing in.
const AUTH_PATHS: [&str; 10] = [
    "/login",
    "/register",
    "/forgot",
    "/reset",
    "/recover",
    "/verify",
    "/authorize-ip",
    "/oauth2/authorize",
    "/invite/",
    "/gift/",
];

/// Whether this path belongs to signing in, where Tab does not explain keyboard mode.
pub fn is_auth_path(path: &str) -> bool {
    AUTH_PATHS.iter().any(|start| path.starts_with(start))
}

fn active_element() -> Option<web::Element> {
    dom::document().active_element()
}

fn can_redirect_tab_to_message_box(event: &web::KeyboardEvent) -> bool {
    let Some(message_box) = dom::document().query_selector(CHANNEL_TEXTAREA_SELECTOR).ok().flatten() else {
        return false;
    };
    let is_disabled = message_box.dyn_ref::<web::HtmlTextAreaElement>().is_some_and(|x| x.disabled())
        || message_box.get_attribute("aria-disabled").as_deref() == Some("true");
    if event.shift_key() || is_disabled || message_box.closest("[inert]").is_ok_and(|inert| inert.is_some()) {
        return false;
    }
    let Some(active) = active_element() else { return true };
    let nothing = active.tag_name() == "BODY" || active.tag_name() == "HTML";
    nothing || (is_message_box(&active) && active.closest(FOCUS_TRAPPING_OVERLAYS).is_ok_and(|over| over.is_none()))
}

fn is_from_real_device(event: &web::MouseEvent) -> bool {
    if !event.is_trusted() {
        return false;
    }
    match event.dyn_ref::<web::PointerEvent>() {
        Some(pointer) => !pointer.pointer_type().is_empty(),
        None => event.detail() > 0 || event.screen_x() != 0 || event.screen_y() != 0,
    }
}

fn is_navigation(event: &web::KeyboardEvent) -> bool {
    let key = event.key();
    let is_caret = TEXT_CARET_KEYS.contains(&&*key);
    (is_caret || key == "F6")
        && !(event.ctrl_key() || event.alt_key() || event.meta_key())
        && !(is_caret && active_element().is_some_and(|active| is_editable_element(&active)))
}

/// Turns `keyboard_mode()` on by the keys that move about and off by the mouse, shows the focus rings with it, and
/// remembers for the jumps between sections what had the focus. Once in the window's outermost component of the pages.
/// `is_auth_page`: [`is_auth_path`] of the present path. `focus_message_box` puts the cursor into the message box
/// (`FOCUS_TEXTAREA` with `enterKeyboardMode`): Tab does that while nothing has the focus.
pub fn use_keyboard_mode_listener(is_auth_page: bool, focus_message_box: Callback<()>) {
    let focus_message_box = use_latest(move |()| focus_message_box.call(()));
    use_effect(is_auth_page, move || {
        let at_start = if dom::document().has_focus().unwrap_or(false) { 0.0 } else { f64::NEG_INFINITY };
        let focused_at = Rc::new(Cell::new(at_start));
        let pending = Rc::new(RefCell::new(None::<web::KeyboardEvent>));
        let handle_tab = Callback::new(move |event: web::KeyboardEvent| {
            if !rx::untracked(|| keyboard_mode().enabled()) && can_redirect_tab_to_message_box(&event) {
                event.prevent_default();
                return focus_message_box.call(());
            }
            keyboard_mode().enter(!is_auth_page);
        });
        let window = dom::window();
        let focused = Listener::new(&window, "focus", with!((focused_at) move |_: web::Event| focused_at.set(now())));
        let pressed = with!((pending, handle_tab) move |event: web::KeyboardEvent| {
            if event.key() != "Tab" {
                if is_navigation(&event) {
                    keyboard_mode().enter(false);
                }
                return;
            }
            let in_message_box = active_element().is_some_and(|active| is_message_box(&active));
            pending.replace(in_message_box.then(|| event.clone()));
            if !in_message_box {
                handle_tab.call(event);
            }
        });
        // The message box may use Tab itself: then only what it leaves counts.
        let after_message_box = move |event: web::KeyboardEvent| {
            if pending.borrow().as_ref() != Some(&event) {
                return;
            }
            pending.take();
            if !event.default_prevented() {
                handle_tab.call(event);
            }
        };
        let pointed = move |event: web::MouseEvent| {
            if !is_from_real_device(&event) {
                return;
            }
            record_pointer_activation_focus_target(activatable_focus_target(event.target()));
            if now() - focused_at.get() > REFOCUS_THRESHOLD_MS {
                keyboard_mode().exit();
            }
        };
        let listeners = (
            focused,
            Listener::with(&window, "keydown", Listen::CAPTURE, pressed),
            Listener::new(&window, "keydown", after_message_box),
            Listener::with(&window, "mousedown", Listen::CAPTURE, pointed.clone()),
            Listener::with(&window, "pointerdown", Listen::CAPTURE, pointed),
        );
        move || drop(listeners)
    });
    use_effect((), install_jump_section_focus_memory);
    let enabled = keyboard_mode().enabled();
    use_layout_effect(enabled, move || set_rings_enabled(enabled));
    use_effect((), || defocus_on_focus_target_click(&dom::window()));
}
