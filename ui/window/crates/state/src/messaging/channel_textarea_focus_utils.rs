// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ChannelTextareaFocusUtils.ts

use crate::component_bus::{FocusTextarea, FOCUS_TEXTAREA};
use base::Id;
use host::timers::Timer;
use std::mem::forget;
use ui_base::state::keyboard_mode;
use view::web::HtmlElement;
use view::Frame;
use wasm_bindgen::JsCast;

const JUMP_FOCUS_DELAY_MS: f64 = 300.0;
const JUMP_FOCUS_TIMEOUT_MS: f64 = 3000.0;

fn request_focus(channel_id: Id) {
    FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(channel_id), enter_keyboard_mode: false });
}

fn at_next_frame_and_after(ms: f64, run: impl Fn() + Clone + 'static) {
    let soon = run.clone();
    forget(Frame::next(move |_| soon()));
    forget(Timer::after(ms, run));
}

pub fn focus_channel_textarea_after_navigation(channel_id: Id) {
    at_next_frame_and_after(300.0, move || request_focus(channel_id));
}

pub fn focus_channel_textarea_from_keybind(channel_id: Id) {
    FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(channel_id), enter_keyboard_mode: true });
}

pub fn focus_channel_textarea_if_focus_lost(channel_id: Id) {
    at_next_frame_and_after(300.0, move || {
        let document = view::dom::document();
        let is_elsewhere = document.active_element().is_some_and(|active| {
            active.is_connected() && !document.body().is_some_and(|body| *active == **body)
        });
        if !is_elsewhere {
            request_focus(channel_id);
        }
    });
}

/// The message that was jumped to when the keyboard is used, otherwise the text field.
pub fn focus_message_after_jump(channel_id: Id, message_id: Id) {
    if !keyboard_mode().enabled() {
        focus_channel_textarea_after_navigation(channel_id);
        return;
    }
    let deadline = view::js_sys::Date::now() + JUMP_FOCUS_TIMEOUT_MS;
    forget(Timer::after(JUMP_FOCUS_DELAY_MS, move || try_to_focus_message(channel_id, message_id, deadline)));
}

fn try_to_focus_message(channel_id: Id, message_id: Id, deadline: f64) {
    let id = format!("chat-messages-{channel_id}-{message_id}");
    let article = view::dom::document().get_element_by_id(&id).and_then(|found| found.dyn_into::<HtmlElement>().ok());
    if let Some(article) = article {
        let how = view::web::FocusOptions::new();
        how.set_prevent_scroll(true);
        let _ = article.focus_with_options(&how);
    } else if view::js_sys::Date::now() < deadline {
        forget(Frame::next(move |_| try_to_focus_message(channel_id, message_id, deadline)));
    } else {
        request_focus(channel_id);
    }
}
