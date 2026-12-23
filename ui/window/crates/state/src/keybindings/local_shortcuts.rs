// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindManager.ts

//! Shortcuts of keys and mouse buttons while the window has the focus.

use super::awaited::{AwaitedMessageFocus, AwaitedReadStates};
use super::combo_shortcut_strings::combo_to_combokeys_strings;
use super::editable_element::*;
use super::keybind_event_utils::*;
use super::keybind_manager::{keybind_manager, KeybindManager, KeybindPress};
use super::modal_suppression::*;
use super::runtime_keybinds::*;
use super::shortcut_priority::local_shortcut_action_priority;
use crate::input::input_keybind::{input_keybind, platform, KeybindSection};
use crate::input::keybind_commands::KeybindCommand;
use crate::input::keyboard_shortcut_layout_utils::should_use_keyboard_shortcuts_overlay_fallback;
use crate::slots::INCOMING_CALL;
use crate::{message_focus, read_states};
use indexmap::IndexMap;
use std::cmp::Reverse;
use ui::keybind_hint::KeyCombo;
use ui_base::state::keyboard_mode;
use view::web::{KeyboardEvent, MouseEvent};
use view::{Listen, Listener};

/// A key event with what is asked of it again and again.
struct Pressed<'a> {
    event: &'a KeyboardEvent,
    keys: KeyPress,
    is_press: bool,
}

impl KeybindManager {
    pub(super) fn refresh_local_shortcuts(&'static self) {
        if self.combokeys.borrow().is_none() || self.is_suspended() {
            return;
        }
        self.reset_combokeys();
        self.active_local_presses.take();
        self.keyboard_listeners.take();
        self.mouse_listeners.take();
        self.editable_listeners.take();
        self.release_gamepad_shortcuts();
        let resolved = self.resolved_keybinds();
        let mut groups: IndexMap<String, Vec<RuntimeKeybind>> = IndexMap::new();
        for entry in resolved.iter().filter(|entry| self.can_bind_local_shortcut(entry)) {
            for shortcut in combo_to_combokeys_strings(&entry.combo) {
                groups.entry(shortcut).or_default().push(entry.clone());
            }
        }
        for (shortcut, entries) in groups {
            self.bind_local_shortcut_group(shortcut, order_local_shortcut_group(entries));
        }
        if resolved.iter().any(|entry| self.can_bind_local_shortcut(entry)) {
            self.keyboard_listeners.replace(listen_to_keys(|event, press| self.handle_local_keyboard_shortcut(event, press)));
        }
        if resolved.iter().any(|entry| self.should_capture_in_editable(entry)) {
            self.editable_listeners.replace(listen_to_keys(|event, press| self.handle_local_editable_capture(event, press)));
        }
        if resolved.iter().any(|entry| is_mouse_shortcut(entry)) {
            self.mouse_listeners.replace(listen_to_mouse(|event, press| self.handle_local_mouse_shortcut(event, press)));
        }
        self.refresh_gamepad_polling();
    }

    fn can_bind_local_shortcut(&self, entry: &RuntimeKeybind) -> bool {
        !is_hold_action(entry.action)
            && self.handlers.borrow().contains_key(&entry.action)
            && !is_web_reserved_zoom_shortcut(entry.action, &entry.combo)
            && (entry.combo.modifier_only || !combo_to_combokeys_strings(&entry.combo).is_empty())
    }

    /// `EDITABLE_CAPTURE_SHORTCUT_ACTIONS`
    fn should_capture_in_editable(&self, entry: &RuntimeKeybind) -> bool {
        use crate::input::input_keybind::EditableFocusShortcutBehavior::Allow;
        entry.action == KeybindCommand::ChatUpload
            && self.can_bind_local_shortcut(entry)
            && entry.editable_focus_behavior == Some(Allow)
    }

    fn active_keybinds(&self, wanted: impl Fn(&RuntimeKeybind) -> bool) -> Vec<RuntimeKeybind> {
        let resolved = self.resolved_keybinds();
        let active = resolved.iter().filter(|entry| self.is_action_allowed_for_current_view(entry.action) && wanted(entry));
        order_local_shortcut_group(active.cloned().collect())
    }

    fn handle_local_editable_capture(&self, event: &KeyboardEvent, is_press: bool) {
        if event.default_prevented() {
            return;
        }
        let editable = editable_element(event.target().as_ref());
        if !editable.is_some_and(|element| is_channel_textarea_element(&element)) {
            return;
        }
        let pressed = Pressed { event, keys: event.into(), is_press };
        for entry in self.active_keybinds(|entry| self.should_capture_in_editable(entry)) {
            if matches_combo(&entry.combo, &pressed.keys, platform().mac) && self.dispatch_local_shortcut(&entry, &pressed) {
                stop(event);
                return;
            }
        }
    }

    fn handle_local_mouse_shortcut(&self, event: &MouseEvent, is_press: bool) {
        for binding in self.resolved_keybinds().iter().filter(|entry| is_mouse_shortcut(entry)) {
            if !self.is_action_allowed_for_current_view(binding.action)
                || binding.combo.mouse_button != Some(i32::from(event.button()))
                || (is_press && should_suppress_local_shortcut_for_modal_focus(binding, event.target().as_ref()))
            {
                continue;
            }
            let Some(id) = binding.hook_shortcut_id() else { continue };
            let goes_on = if is_press {
                combo_modifiers_match(&binding.combo, event.into()) && self.active_local_presses.borrow_mut().insert(id)
            } else {
                self.active_local_presses.borrow_mut().remove(&id)
            };
            if goes_on {
                let press = KeybindPress {
                    press: is_press,
                    source_id: binding.source_id(),
                    shift_key: event.shift_key(),
                    ..KeybindPress::default()
                };
                self.fire_shortcut_handler(binding, press);
            }
        }
    }

    fn clear_active_local_keyboard_shortcut(&self, entry: &RuntimeKeybind, id: &str) {
        let mut active = self.active_local_presses.borrow_mut();
        active.remove(id);
        for shortcut in combo_to_combokeys_strings(&entry.combo) {
            active.remove(&shortcut);
        }
    }

    fn handle_local_keyboard_shortcut(&self, event: &KeyboardEvent, is_press: bool) {
        if event.default_prevented() {
            return;
        }
        let mac = platform().mac;
        let pressed = Pressed { event, keys: event.into(), is_press };
        let keys = &pressed.keys;
        for entry in self.active_keybinds(|entry| self.can_bind_local_shortcut(entry)) {
            let id = local_keyboard_shortcut_id(&entry.combo);
            let is_active = self.active_local_presses.borrow().contains(&id);
            if !is_press {
                if !is_active {
                    continue;
                }
                if !trigger_matches_combo(&entry.combo, keys, mac) {
                    if releases_combo_modifier(&entry.combo, keys, mac) {
                        self.clear_active_local_keyboard_shortcut(&entry, &id);
                    }
                    continue;
                }
                self.clear_active_local_keyboard_shortcut(&entry, &id);
                if self.dispatch_local_shortcut(&entry, &pressed) {
                    stop(event);
                }
                return;
            }
            if !starts_combo_press(&entry.combo, keys, mac) {
                continue;
            }
            if is_active {
                if !can_recover_stale_mac_meta_press(&entry.combo, keys, mac) {
                    continue;
                }
                self.clear_active_local_keyboard_shortcut(&entry, &id);
            }
            if self.dispatch_local_shortcut(&entry, &pressed) {
                self.active_local_presses.borrow_mut().insert(id);
                stop(event);
                return;
            }
        }
        if is_press && self.resolved_keybinds().iter().any(|entry| self.claims_browser_default(entry, &pressed)) {
            event.prevent_default();
        }
    }

    /// The browser's own Ctrl shortcuts must not come through where ours does nothing at the moment.
    fn claims_browser_default(&self, entry: &RuntimeKeybind, pressed: &Pressed) -> bool {
        let combo = &entry.combo;
        (combo.ctrl || combo.ctrl_or_meta || combo.meta)
            && !self.is_suspended()
            && !self.route_suspended.get()
            && self.can_bind_local_shortcut(entry)
            && matches_combo(combo, &pressed.keys, platform().mac)
            && !input_keybind().is_action_muted(entry.action)
            && self.is_action_available_for_local_shortcut(entry.action)
            && (!entry.requires_message_focus || message_focus().get_focused_message().is_some())
            && (!entry.requires_keyboard_mode || keyboard_mode().enabled())
            && !should_suppress_shortcut_for_fullscreen_media(Some(&pressed.keys.key))
            && !(is_text_editing_shortcut(&pressed.keys) && editable_element(pressed.event.target().as_ref()).is_some())
    }

    fn is_action_available_for_local_shortcut(&self, action: KeybindCommand) -> bool {
        match action {
            KeybindCommand::VoiceAnswerCall | KeybindCommand::VoiceDeclineCall => {
                INCOMING_CALL.is_filled() && INCOMING_CALL.call(()).is_some()
            }
            KeybindCommand::ChatMarkChannelRead => {
                self.current_channel_id().is_some_and(|channel| read_states().has_unread(channel))
            }
            KeybindCommand::ChatFocusTextarea => {
                let composer = view::dom::document().query_selector(CHANNEL_TEXTAREA_SELECTOR).ok().flatten();
                self.current_channel_id().is_some()
                    && composer.is_some_and(|it| it.get_attribute("aria-disabled").as_deref() != Some("true"))
            }
            _ => true,
        }
    }

    fn dispatch_local_shortcut(&self, entry: &RuntimeKeybind, pressed: &Pressed) -> bool {
        let (action, Pressed { event, keys, is_press }) = (entry.action, pressed);
        let Some(handler) = self.handler(action) else { return false };
        if (*is_press && keys.repeat)
            || self.is_suspended()
            || !self.is_action_allowed_for_current_view(action)
            || !trigger_matches_combo(&entry.combo, keys, platform().mac)
            || should_ignore_local_shortcut(entry, pressed)
            || input_keybind().is_action_muted(action)
            || (entry.requires_keyboard_mode && !keyboard_mode().enabled())
            || (action == KeybindCommand::ChatFocusTextarea && (keyboard_mode().enabled() || !is_focus_on_document_body()))
            || !self.is_action_available_for_local_shortcut(action)
        {
            return false;
        }
        let focused_message = entry.requires_message_focus.then(|| message_focus().get_focused_message()).flatten();
        if entry.requires_message_focus && focused_message.is_none() {
            return false;
        }
        let focused_channel = focused_message.as_ref().and_then(|_| message_focus().get_focused_channel());
        handler(&KeybindPress {
            press: *is_press,
            source_id: entry.source_id(),
            shift_key: keys.shift,
            focused_message,
            focused_channel,
        });
        if *is_press {
            if action == KeybindCommand::SystemToggleShortcutsOverlay
                && should_use_keyboard_shortcuts_overlay_fallback(&keys.key, &keys.code, keys.shift)
            {
                view::queue_microtask(|| input_keybind().use_keyboard_shortcuts_overlay_fallback());
            }
            if !should_preserve_editable_default(entry, event) {
                event.prevent_default();
            }
        }
        true
    }

    /// Once more after the page had the key, for what the first listener let through.
    fn bind_local_shortcut_group(&self, shortcut: String, entries: Vec<RuntimeKeybind>) {
        let entries = std::rc::Rc::new(entries);
        if let Some(combokeys) = &*self.combokeys.borrow() {
            let (all, name) = (entries.clone(), shortcut.clone());
            combokeys.bind(&shortcut, "keydown", move |event| {
                let manager = keybind_manager();
                if event.repeat() || manager.active_local_presses.borrow().contains(&name) {
                    return;
                }
                let pressed = Pressed { event, keys: event.into(), is_press: true };
                if all.iter().any(|entry| manager.dispatch_local_shortcut(entry, &pressed)) {
                    manager.active_local_presses.borrow_mut().insert(name.clone());
                }
            });
            let name = shortcut.clone();
            combokeys.bind(&shortcut, "keyup", move |event| {
                let manager = keybind_manager();
                if manager.active_local_presses.borrow_mut().remove(&name) {
                    let pressed = Pressed { event, keys: event.into(), is_press: false };
                    let _ = entries.iter().any(|entry| manager.dispatch_local_shortcut(entry, &pressed));
                }
            });
        }
    }
}

pub(super) fn listen_to_keys(run: impl Fn(&KeyboardEvent, bool) + Copy + 'static) -> Vec<Listener> {
    let window = view::dom::window();
    vec![
        Listener::with(&window, "keydown", Listen::CAPTURE, move |event| run(&event, true)),
        Listener::with(&window, "keyup", Listen::CAPTURE, move |event| run(&event, false)),
    ]
}

pub(super) fn listen_to_mouse(run: impl Fn(&MouseEvent, bool) + Copy + 'static) -> Vec<Listener> {
    vec![
        Listener::with(&view::dom::window(), "mousedown", Listen::CAPTURE, move |event| run(&event, true)),
        Listener::with(&view::dom::document(), "mouseup", Listen::CAPTURE, move |event| run(&event, false)),
    ]
}

fn stop(event: &KeyboardEvent) {
    event.stop_propagation();
    event.stop_immediate_propagation();
}

fn is_mouse_shortcut(entry: &RuntimeKeybind) -> bool {
    !is_hold_action(entry.action) && entry.combo.mouse_button.is_some()
}

fn local_keyboard_shortcut_id(combo: &KeyCombo) -> String {
    let KeyCombo { key, code, ctrl_or_meta, ctrl, alt, shift, meta, .. } = combo;
    let code = code.as_deref().unwrap_or("");
    format!("{key:?} {code:?} {ctrl_or_meta} {ctrl} {alt} {shift} {meta}")
}

fn order_local_shortcut_group(mut entries: Vec<RuntimeKeybind>) -> Vec<RuntimeKeybind> {
    entries.sort_by_key(|entry| Reverse(local_shortcut_action_priority(entry.action)));
    entries
}

/// `isWebReservedZoomShortcut`: the browser zooms by itself.
fn is_web_reserved_zoom_shortcut(action: KeybindCommand, combo: &KeyCombo) -> bool {
    if !(combo.ctrl_or_meta || combo.ctrl || combo.meta) || combo.alt {
        return false;
    }
    let key = combo.code.as_deref().unwrap_or(&combo.key).trim().to_lowercase();
    match action {
        KeybindCommand::SystemZoomIn => matches!(key.as_str(), "=" | "+" | "equal" | "numpadadd"),
        KeybindCommand::SystemZoomOut => matches!(key.as_str(), "-" | "_" | "minus" | "numpadsubtract"),
        KeybindCommand::SystemZoomReset => matches!(key.as_str(), "0" | ")" | "digit0" | "numpad0"),
        _ => false,
    }
}

fn is_focus_on_document_body() -> bool {
    let document = view::dom::document();
    let Some(active) = document.active_element() else { return true };
    document.body().is_some_and(|body| *body == active) || document.document_element() == Some(active)
}

fn should_ignore_local_shortcut(entry: &RuntimeKeybind, pressed: &Pressed) -> bool {
    let target = pressed.event.target();
    if should_suppress_shortcut_for_fullscreen_media(Some(&pressed.keys.key))
        || should_suppress_local_shortcut_for_modal_focus(entry, target.as_ref())
        || should_leave_escape_to_overlay(entry, target.as_ref())
    {
        return true;
    }
    let Some(editable) = editable_element(target.as_ref()) else { return false };
    if matches!(entry.action, KeybindCommand::NavSectionNext | KeybindCommand::NavSectionPrev) {
        return false;
    }
    if is_text_editing_shortcut(&pressed.keys) {
        return true;
    }
    let is_allowed = entry.section == KeybindSection::VoiceAndVideo
        || (is_channel_textarea_element(&editable)
            && should_allow_local_shortcut_for_channel_textarea(entry, || get_editable_element_value(&editable)));
    let combo = &entry.combo;
    let has_modifier = combo.ctrl || combo.ctrl_or_meta || combo.alt || combo.meta;
    !is_allowed && (!has_modifier || entry.ignore_while_typing)
}

fn should_preserve_editable_default(entry: &RuntimeKeybind, event: &KeyboardEvent) -> bool {
    let combo = &entry.combo;
    !(combo.ctrl || combo.ctrl_or_meta || combo.meta)
        && entry.section == KeybindSection::VoiceAndVideo
        && editable_element(event.target().as_ref()).is_some()
}
