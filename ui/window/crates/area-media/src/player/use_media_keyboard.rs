// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/media_player/hooks/useMediaKeyboard.ts

use ui_base::utils::editable_element::is_editable_element;
use view::prelude::*;

const CONTROL_SELECTOR: &str = "a[href],button,input,select,textarea,[contenteditable=\"true\"],[role=\"button\"],\
[role=\"slider\"],[tabindex]";
const FOCUSABLE_SELECTOR: &str = "a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),\
textarea:not([disabled]),[contenteditable=\"true\"],[tabindex]:not([tabindex=\"-1\"])";

/// What a key asks of a video.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MediaKey {
    TogglePlay,
    SeekBackward,
    SeekForward,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    ToggleFullscreen,
    SeekPercentage(f64),
}

fn media_key(key: &str) -> Option<MediaKey> {
    Some(match key {
        " " | "Space" | "Spacebar" | "k" | "K" | "MediaPlayPause" => MediaKey::TogglePlay,
        "j" | "J" | "ArrowLeft" => MediaKey::SeekBackward,
        "l" | "L" | "ArrowRight" => MediaKey::SeekForward,
        "ArrowUp" => MediaKey::VolumeUp,
        "ArrowDown" => MediaKey::VolumeDown,
        "m" | "M" => MediaKey::ToggleMute,
        "f" | "F" => MediaKey::ToggleFullscreen,
        "Home" => MediaKey::SeekPercentage(0.0),
        "End" => MediaKey::SeekPercentage(100.0),
        digit if digit.len() == 1 => MediaKey::SeekPercentage(f64::from(digit.chars().next()?.to_digit(10)?) * 10.0),
        _ => return None,
    })
}

fn has_modifier(event: &web::KeyboardEvent) -> bool {
    event.ctrl_key() || event.meta_key() || event.alt_key()
}

/// Whether the focused button, slider or field inside needs the key itself.
fn is_owned_by_control(event: &web::KeyboardEvent, container: &HtmlElement) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<web::Element>().ok());
    let control = target.filter(|target| container.contains(Some(target)));
    let control = control.and_then(|target| target.closest(CONTROL_SELECTOR).ok().flatten());
    let Some(control) = control.filter(|control| control != container.unchecked_ref::<web::Element>()) else {
        return false;
    };
    if !container.contains(Some(&control)) {
        return false;
    }
    let (key, role) = (event.key(), control.get_attribute("role"));
    match role.as_deref() {
        Some("slider") => {
            matches!(key.as_str(), "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End")
        }
        role if role == Some("button") || control.tag_name() == "BUTTON" => {
            matches!(key.as_str(), " " | "Space" | "Spacebar" | "Enter")
        }
        _ => is_editable_element(&control),
    }
}

fn stop(event: &web::KeyboardEvent) {
    event.prevent_default();
    event.stop_propagation();
    event.stop_immediate_propagation();
}

fn focus(element: &HtmlElement) {
    let how = web::FocusOptions::new();
    how.set_prevent_scroll(true);
    let _ = element.focus_with_options(&how);
}

/// Tab goes round inside what fills the screen.
fn trap_focus(event: &web::KeyboardEvent, container: &HtmlElement) {
    stop(event);
    let found = container.query_selector_all(FOCUSABLE_SELECTOR).ok();
    let all = found.iter().flat_map(|found| (0..found.length()).filter_map(|index| found.item(index)));
    let all: Vec<HtmlElement> = all
        .filter_map(|node| node.dyn_into::<HtmlElement>().ok())
        .filter(|element| {
            let is_hidden = element.hidden() || element.get_attribute("aria-hidden").as_deref() == Some("true");
            element.tab_index() >= 0 && !is_hidden && element.get_client_rects().length() > 0
        })
        .collect();
    let active = dom::document().active_element();
    let index = all.iter().position(|element| Some(element.unchecked_ref()) == active.as_ref());
    let next = match index {
        _ if all.is_empty() => return focus(container),
        None if event.shift_key() => all.len() - 1,
        None => 0,
        Some(index) if event.shift_key() => (index + all.len() - 1) % all.len(),
        Some(index) => (index + 1) % all.len(),
    };
    if let Some(element) = all.get(next) {
        focus(element);
    }
}

/// Hears keys while the focus is inside `container`, and with `captures_document` all of them.
pub fn use_media_keyboard(container: Ref<Option<HtmlElement>>, captures_document: bool, on_key: impl Fn(MediaKey) + 'static) {
    let on_key = use_latest(on_key);
    let handle = use_callback((), move |(event, allows_editable): (web::KeyboardEvent, bool)| {
        if has_modifier(&event) || container.get().is_some_and(|container| is_owned_by_control(&event, &container)) {
            return false;
        }
        let target = event.target().and_then(|target| target.dyn_into::<web::Element>().ok());
        if !allows_editable && target.is_some_and(|target| is_editable_element(&target)) {
            return false;
        }
        let Some(key) = media_key(&event.key()) else { return false };
        event.prevent_default();
        let once = matches!(key, MediaKey::TogglePlay | MediaKey::ToggleMute | MediaKey::ToggleFullscreen);
        if !(once && event.repeat()) {
            on_key.call(key);
        }
        true
    });
    use_effect((), with!((handle) move || {
        let container = container.get()?;
        let around = container.clone();
        Some(Listener::new(&container, "keydown", move |event: web::KeyboardEvent| {
            if around.contains(dom::document().active_element().as_deref()) {
                handle.call((event, false));
            }
        }))
    }));
    use_effect(captures_document, move || {
        captures_document.then(|| {
            Listener::with(&dom::document(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
                let Some(container) = container.get() else { return };
                let key = event.key();
                if key == "Tab" {
                    return trap_focus(&event, &container);
                }
                if key == "Escape" || is_owned_by_control(&event, &container) {
                    return;
                }
                let is_plain = !has_modifier(&event) && !matches!(key.as_str(), "Shift" | "Control" | "Alt" | "Meta");
                if handle.call((event.clone(), true)) || is_plain {
                    stop(&event);
                }
            })
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_tenths() {
        assert_eq!(media_key("7"), Some(MediaKey::SeekPercentage(70.0)));
        assert_eq!(media_key("k"), Some(MediaKey::TogglePlay));
        assert_eq!(media_key("x"), None);
        assert_eq!(media_key("Enter"), None);
    }
}
