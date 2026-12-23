// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/KeyboardModeListener.ts
// and fluxer_app/src/features/app/keybindings/utils/EditableElement.ts

use crate::awaiting::user_area::focus_composer;
use router::use_location;
use ui_base::accessibility::install_jump_section_focus_memory;
use ui_base::focus_ring::set_rings_enabled;
use ui_base::state::keyboard_mode;
use ui_base::utils::pointer_activation_focus::{
    activatable_focus_target, defocus_on_focus_target_click, record_pointer_activation_focus_target,
};
use view::prelude::*;
use view::IntoCleanup;

const FOCUS_TRAPPING_OVERLAY_SELECTOR: &str = "[role=\"dialog\"],[role=\"alertdialog\"],[role=\"menu\"],[role=\"listbox\"],[data-floating-ui-portal],[data-popouts-root],[data-rsbs-overlay]";
const CHANNEL_TEXTAREA_SELECTOR: &str = "[data-channel-textarea]";
const NON_TEXT_INPUT_TYPES: [&str; 9] = ["button", "checkbox", "radio", "range", "color", "file", "image", "submit", "reset"];
const REFOCUS_THRESHOLD_MS: f64 = 100.0;
/// `/login` and the like, where the window that explains keyboard mode does not open by itself.
const AUTH_ROUTES: [&str; 10] = [
    "/login", "/register", "/forgot", "/reset", "/recover", "/verify", "/authorize-ip", "/oauth2/authorize", "/invite/", "/gift/",
];

pub fn is_editable_element(target: Option<&web::Element>) -> bool {
    let Some(target) = target.and_then(|target| target.dyn_ref::<HtmlElement>()) else { return false };
    if target.is_content_editable() || target.tag_name() == "TEXTAREA" {
        return true;
    }
    let input = target.dyn_ref::<web::HtmlInputElement>();
    input.is_some_and(|input| !NON_TEXT_INPUT_TYPES.contains(&input.type_().to_lowercase().as_str()))
}
pub fn is_channel_textarea_element(target: &web::Element) -> bool {
    target.matches(CHANNEL_TEXTAREA_SELECTOR).unwrap_or(false)
}
fn is_channel_textarea(target: Option<&web::Element>) -> bool {
    is_editable_element(target) && target.is_some_and(is_channel_textarea_element)
}
fn is_inside(element: &web::Element, selector: &str) -> bool {
    element.closest(selector).is_ok_and(|found| found.is_some())
}

fn can_redirect_tab_to_composer(event: &web::KeyboardEvent) -> bool {
    let document = dom::document();
    let Some(composer) = document.query_selector(CHANNEL_TEXTAREA_SELECTOR).ok().flatten() else { return false };
    if event.shift_key()
        || composer.has_attribute("disabled")
        || composer.get_attribute("aria-disabled").as_deref() == Some("true")
        || is_inside(&composer, "[inert]")
    {
        return false;
    }
    let Some(active) = document.active_element() else { return true };
    let nothing_focused = matches!(active.tag_name().as_str(), "BODY" | "HTML");
    (nothing_focused || is_channel_textarea(Some(&active))) && !is_inside(&active, FOCUS_TRAPPING_OVERLAY_SELECTOR)
}

fn is_pointer_from_real_device(event: &web::MouseEvent) -> bool {
    if !event.is_trusted() {
        return false;
    }
    match event.dyn_ref::<web::PointerEvent>() {
        Some(event) => !event.pointer_type().is_empty(),
        None => event.detail() > 0 || event.screen_x() != 0 || event.screen_y() != 0,
    }
}

fn should_enter_keyboard_mode_for_key(event: &web::KeyboardEvent) -> bool {
    let moves_caret = match event.key().as_str() {
        "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End" => true,
        "F6" => false,
        _ => return false,
    };
    !(event.ctrl_key() || event.alt_key() || event.meta_key())
        && !(moves_caret && is_editable_element(dom::document().active_element().as_ref()))
}

fn now() -> f64 {
    dom::window().performance().map_or(0.0, |clock| clock.now())
}

fn is_auth_route(path: &str) -> bool {
    AUTH_ROUTES.iter().any(|route| path.starts_with(route))
}

#[component]
pub fn KeyboardModeListener() -> Node {
    let enabled = keyboard_mode().enabled();
    let is_auth_route = is_auth_route(&use_location().pathname());
    let last_window_focus_time = use_ref(|| 0.0);
    let pending_composer_tab = use_ref(|| None::<web::KeyboardEvent>);
    use_effect(is_auth_route, move || {
        last_window_focus_time.set(if dom::document().has_focus().unwrap_or(false) { 0.0 } else { f64::NEG_INFINITY });
        pending_composer_tab.set(None);
        let handle_tab = move |event: &web::KeyboardEvent| {
            if !untracked(|| keyboard_mode().enabled()) && can_redirect_tab_to_composer(event) {
                event.prevent_default();
                focus_composer(true);
                return;
            }
            keyboard_mode().enter(!is_auth_route);
        };
        let handle_key_down = move |event: web::KeyboardEvent| {
            if event.key() != "Tab" {
                if should_enter_keyboard_mode_for_key(&event) {
                    keyboard_mode().enter(false);
                }
                return;
            }
            pending_composer_tab.set(None);
            if is_channel_textarea(dom::document().active_element().as_ref()) {
                pending_composer_tab.set(Some(event));
                return;
            }
            handle_tab(&event);
        };
        let handle_composer_tab_after_dispatch = move |event: web::KeyboardEvent| {
            if !pending_composer_tab.with(|pending| pending.as_ref() == Some(&event)) {
                return;
            }
            pending_composer_tab.set(None);
            if !event.default_prevented() {
                handle_tab(&event);
            }
        };
        let handle_pointer = move |event: web::MouseEvent| {
            if !is_pointer_from_real_device(&event) {
                return;
            }
            record_pointer_activation_focus_target(activatable_focus_target(event.target()));
            if now() - last_window_focus_time.get() > REFOCUS_THRESHOLD_MS {
                keyboard_mode().exit();
            }
        };
        let window = dom::window();
        vec![
            Listener::new(&window, "focus", move |_: web::Event| last_window_focus_time.set(now())),
            Listener::with(&window, "keydown", Listen::CAPTURE, handle_key_down),
            Listener::new(&window, "keydown", handle_composer_tab_after_dispatch),
            Listener::with(&window, "mousedown", Listen::CAPTURE, handle_pointer),
            Listener::with(&window, "pointerdown", Listen::CAPTURE, handle_pointer),
        ]
    });
    use_effect((), install_jump_section_focus_memory);
    use_layout_effect(enabled, move || set_rings_enabled(enabled));
    use_effect((), || defocus_on_focus_target_click(&dom::window()).into_cleanup());
    Node::Empty
}

#[cfg(test)]
mod tests {
    use super::is_auth_route;

    #[test]
    fn auth_routes() {
        assert!(is_auth_route("/login") && is_auth_route("/invite/abc") && is_auth_route("/login/x"));
        assert!(!is_auth_route("/channels/@me") && !is_auth_route("/invite"));
    }
}
