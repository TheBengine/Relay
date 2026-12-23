// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindManager.ts

//! Buttons of a gamepad. The browser tells of none, so they are looked at 20 times a second while one is connected.

use super::keybind_manager::{KeybindManager, KeybindPress};
use super::runtime_keybinds::*;
use host::timers::Timer;
use view::web::{Event, Gamepad, GamepadButton};
use view::Listener;
use wasm_bindgen::JsCast;

const GAMEPAD_POLL_INTERVAL_MS: f64 = 50.0;
const GAMEPAD_BUTTON_PRESS_THRESHOLD: f64 = 0.5;

fn connected_gamepads() -> Vec<Gamepad> {
    let pads = view::dom::window().navigator().get_gamepads().unwrap_or_default();
    pads.iter().filter_map(|pad| pad.dyn_into().ok()).collect()
}

fn is_gamepad_button_pressed(pads: &[Gamepad], button: u32) -> bool {
    pads.iter().any(|pad| {
        let button = pad.buttons().get(button).dyn_into::<GamepadButton>();
        button.is_ok_and(|button| button.pressed() || button.value() >= GAMEPAD_BUTTON_PRESS_THRESHOLD)
    })
}

/// The buttons that are down now, each with the number of its gamepad.
pub fn pressed_gamepad_buttons() -> Vec<(u32, u32)> {
    let pads = connected_gamepads();
    let pressed = |pad: &Gamepad| {
        let index = pad.index();
        let is_down = |button: &u32| is_gamepad_button_pressed(std::slice::from_ref(pad), *button);
        (0..pad.buttons().length()).filter(is_down).map(|button| (index, button)).collect::<Vec<_>>()
    };
    pads.iter().flat_map(pressed).collect()
}

fn is_gamepad_shortcut(entry: &RuntimeKeybind) -> bool {
    !is_hold_action(entry.action) && entry.combo.gamepad_button.is_some()
}

impl KeybindManager {
    fn has_gamepad_bindings(&self) -> bool {
        self.hold_bindings().iter().any(|binding| binding.combo.gamepad_button.is_some())
            || self.resolved_keybinds().iter().any(is_gamepad_shortcut)
    }

    pub(super) fn refresh_gamepad_polling(&'static self) {
        if !self.has_gamepad_bindings() {
            self.stop_gamepad_polling();
            self.gamepad_listeners.take();
            return;
        }
        if self.gamepad_listeners.borrow().is_empty() {
            let window = view::dom::window();
            self.gamepad_listeners.replace(vec![
                Listener::new(&window, "gamepadconnected", |_: Event| self.handle_gamepad_connected()),
                Listener::new(&window, "gamepaddisconnected", |_: Event| self.handle_gamepad_disconnected()),
            ]);
        }
        if connected_gamepads().is_empty() {
            self.stop_gamepad_polling();
        } else {
            self.start_gamepad_polling();
        }
    }

    fn start_gamepad_polling(&'static self) {
        if self.gamepad_poll.borrow().is_none() {
            self.tick_gamepad_bindings();
            let poll = Timer::every(GAMEPAD_POLL_INTERVAL_MS, || self.tick_gamepad_bindings());
            self.gamepad_poll.replace(Some(poll));
        }
    }

    pub(super) fn stop_gamepad_polling(&self) {
        self.gamepad_poll.take();
        self.release_gamepad_shortcuts();
        self.release_gamepad_hold_bindings();
    }

    pub(super) fn release_gamepad_hold_bindings(&self) {
        for binding in self.hold_bindings().iter().filter(|binding| binding.gamepad_held.take()) {
            self.fire_hold_handler(binding, false, &binding.gamepad_source_id);
        }
    }

    pub(super) fn release_gamepad_shortcuts(&self) {
        for (binding, _) in self.gamepad_shortcuts.take().values().filter(|(_, pressed)| *pressed) {
            self.fire_gamepad_shortcut(binding, false);
        }
    }

    fn fire_gamepad_shortcut(&self, binding: &RuntimeKeybind, press: bool) {
        let source_id = gamepad_source_id_for_keybind(binding.id.as_ref(), binding.action);
        self.fire_shortcut_handler(binding, KeybindPress { press, source_id, ..KeybindPress::default() });
    }

    fn handle_gamepad_connected(&'static self) {
        self.hold_bindings().iter().for_each(|binding| binding.gamepad_held.set(false));
        self.gamepad_shortcuts.take();
        if self.has_gamepad_bindings() {
            self.start_gamepad_polling();
        }
    }

    fn handle_gamepad_disconnected(&self) {
        if connected_gamepads().is_empty() {
            self.stop_gamepad_polling();
        } else {
            self.tick_gamepad_bindings();
        }
    }

    fn tick_gamepad_bindings(&self) {
        let pads = connected_gamepads();
        for binding in self.hold_bindings().iter() {
            let Some(button) = binding.combo.gamepad_button else { continue };
            let pressed = is_gamepad_button_pressed(&pads, button);
            if binding.gamepad_held.replace(pressed) != pressed {
                self.fire_hold_handler(binding, pressed, &binding.gamepad_source_id);
            }
        }
        for binding in self.resolved_keybinds().iter().filter(|entry| is_gamepad_shortcut(entry)) {
            let Some(button) = binding.combo.gamepad_button else { continue };
            if !self.is_action_allowed_for_current_view(binding.action) {
                continue;
            }
            let id = binding.hook_shortcut_id().unwrap_or_else(|| format!("gamepad:{}:{button}", binding.action.as_str()));
            let pressed = is_gamepad_button_pressed(&pads, button);
            let previous = self.gamepad_shortcuts.borrow().get(&id).is_some_and(|(_, pressed)| *pressed);
            if pressed != previous {
                self.gamepad_shortcuts.borrow_mut().insert(id, (binding.clone(), pressed));
                self.fire_gamepad_shortcut(binding, pressed);
            }
        }
    }
}
