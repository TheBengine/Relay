// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindManager.ts

//! Keys and buttons that count as long as they are held: push to talk and the like.

use super::keybind_event_utils::{combo_modifiers_match, normalize_keyboard_shortcut_key};
use super::keybind_manager::{KeybindManager, KeybindPress};
use super::local_shortcuts::{listen_to_keys, listen_to_mouse};
use super::modal_suppression::should_suppress_shortcut_for_fullscreen_media;
use super::runtime_keybinds::*;
use crate::input::input_keybind::{input_keybind, platform};
use crate::input::keyboard_shortcut_layout_utils::should_prefer_layout_key;
use base::Str;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use ui::keybind_hint::KeyCombo;
use view::web::{Event, KeyboardEvent, MouseEvent};
use view::Listener;

#[derive(Clone)]
pub struct HoldBinding {
    action: HoldAction,
    source_id: Str,
    pub(super) gamepad_source_id: Str,
    pub(super) combo: KeyCombo,
    /// Of modifiers that are the whole shortcut.
    pressed_codes: RefCell<HashSet<String>>,
    active_code: RefCell<Option<String>>,
    mouse_active: Cell<bool>,
    pub(super) gamepad_held: Cell<bool>,
}
/// Whether they are the same shortcuts, whatever is held.
impl PartialEq for HoldBinding {
    fn eq(&self, other: &Self) -> bool {
        self.action == other.action && self.source_id == other.source_id && self.combo == other.combo
    }
}

impl HoldBinding {
    fn is_local(&self) -> bool {
        self.combo.has_key() || self.combo.mouse_button.is_some() || self.combo.modifier_only
    }

    fn required_modifier_key_count(&self) -> usize {
        let combo = &self.combo;
        if combo.modifier_only && combo.both_sides {
            return 2;
        }
        let held = [combo.ctrl_or_meta, combo.ctrl, combo.alt, combo.shift, combo.meta];
        held.into_iter().filter(|held| *held).count().max(1)
    }

    fn matches_modifier_only(&self, key: &str) -> bool {
        let combo = &self.combo;
        if combo.ctrl_or_meta {
            return key == if platform().mac { "Meta" } else { "Control" };
        }
        match key {
            "Control" => combo.ctrl,
            "Alt" => combo.alt,
            "Shift" => combo.shift,
            "Meta" => combo.meta,
            _ => false,
        }
    }

    fn matches_key(&self, event: &KeyboardEvent) -> bool {
        let combo = &self.combo;
        let same_key = if should_prefer_layout_key(combo) && !combo.key.is_empty() {
            normalize_keyboard_shortcut_key(&event.key()) == normalize_keyboard_shortcut_key(&combo.key)
        } else {
            match combo.code.as_deref().filter(|code| !code.is_empty()) {
                Some(code) => event.code() == code,
                None => !combo.key.is_empty() && event.key() == *combo.key,
            }
        };
        same_key && combo_modifiers_match(combo, event.into())
    }
}

impl KeybindManager {
    pub(super) fn build_hold_bindings(&self) -> Rc<[HoldBinding]> {
        let in_ptt_mode = input_keybind().is_push_to_talk_effective();
        let actions = if in_ptt_mode { HoldAction::FOR_PTT_MODE } else { HoldAction::FOR_VOICE_ACTIVITY_MODE };
        let customs = input_keybind().get_custom_keybinds();
        let mut bindings = Vec::new();
        for action in actions {
            let command = action.command();
            for entry in customs.iter().filter(|entry| entry.enabled && entry.is_for(command)) {
                let combo = entry.combo.clone();
                if combo.has_key() || combo.gamepad_button.is_some() || combo.mouse_button.is_some() {
                    bindings.push(HoldBinding {
                        action,
                        source_id: source_id_for_keybind(Some(&entry.id), command),
                        gamepad_source_id: gamepad_source_id_for_keybind(Some(&entry.id), command),
                        combo,
                        pressed_codes: RefCell::default(),
                        active_code: RefCell::default(),
                        mouse_active: Cell::default(),
                        gamepad_held: Cell::default(),
                    });
                }
            }
        }
        bindings.into()
    }

    pub(super) fn hold_bindings(&self) -> Rc<[HoldBinding]> {
        self.hold_bindings.borrow().clone()
    }

    pub(super) fn has_local_hold_bindings(&self) -> bool {
        self.hold_bindings().iter().any(HoldBinding::is_local)
    }

    pub(super) fn apply_hold_bindings(&'static self, bindings: Rc<[HoldBinding]>) {
        self.detach_local_hold_listener();
        self.release_gamepad_hold_bindings();
        self.hold_bindings.replace(bindings);
        if !self.is_suspended() && self.is_initialized() && self.has_local_hold_bindings() {
            self.attach_local_hold_listener();
        }
        self.refresh_gamepad_polling();
    }

    pub(super) fn attach_local_hold_listener(&'static self) {
        self.detach_local_hold_listener();
        let mut listeners = listen_to_keys(|event, press| self.handle_hold_key(event, press));
        listeners.extend(listen_to_mouse(|event, press| self.handle_hold_mouse(event, press)));
        listeners.push(Listener::new(&view::dom::window(), "blur", |_: Event| self.release_local_hold_bindings()));
        self.hold_listeners.replace(listeners);
    }

    pub(super) fn detach_local_hold_listener(&self) {
        if !self.hold_listeners.take().is_empty() {
            self.release_local_hold_bindings();
        }
    }

    fn release_local_hold_bindings(&self) {
        for binding in self.hold_bindings().iter().filter(|binding| binding.is_local()) {
            if binding.active_code.take().is_some() {
                self.fire_hold_handler(binding, false, &binding.source_id);
            }
            if binding.pressed_codes.take().len() >= binding.required_modifier_key_count() {
                self.fire_hold_handler(binding, false, &binding.source_id);
            }
            if binding.mouse_active.take() {
                self.fire_hold_handler(binding, false, &binding.source_id);
            }
        }
    }

    fn handle_hold_key(&self, event: &KeyboardEvent, is_press: bool) {
        let code = event.code();
        for binding in self.hold_bindings().iter().filter(|binding| binding.is_local()) {
            let changed = if binding.combo.modifier_only {
                let mut pressed = binding.pressed_codes.borrow_mut();
                let required = binding.required_modifier_key_count();
                if is_press {
                    binding.matches_modifier_only(&event.key()) && pressed.insert(code.clone()) && pressed.len() == required
                } else {
                    pressed.remove(&code) && pressed.len() + 1 == required
                }
            } else {
                let mut active = binding.active_code.borrow_mut();
                let is_active = active.as_ref() == Some(&code);
                if is_press && !is_active && binding.matches_key(event) {
                    *active = Some(code.clone());
                    true
                } else if !is_press && is_active {
                    *active = None;
                    true
                } else {
                    false
                }
            };
            if changed {
                self.fire_hold_handler(binding, is_press, &binding.source_id);
            }
        }
    }

    fn handle_hold_mouse(&self, event: &MouseEvent, is_press: bool) {
        for binding in self.hold_bindings().iter() {
            if binding.combo.mouse_button != Some(i32::from(event.button()))
                || binding.mouse_active.get() == is_press
                || (is_press && !combo_modifiers_match(&binding.combo, event.into()))
            {
                continue;
            }
            binding.mouse_active.set(is_press);
            self.fire_hold_handler(binding, is_press, &binding.source_id);
        }
    }

    pub(super) fn fire_hold_handler(&self, binding: &HoldBinding, press: bool, source_id: &Str) {
        let action = binding.action.command();
        let Some(handler) = self.handler(action) else { return };
        if press
            && (self.is_suspended()
                || !self.is_action_allowed_for_current_view(action)
                || should_suppress_shortcut_for_fullscreen_media(None)
                || input_keybind().is_action_muted(action))
        {
            return;
        }
        handler(&KeybindPress { press, source_id: source_id.clone(), ..KeybindPress::default() });
    }
}
