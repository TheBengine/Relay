// SPDX-License-Identifier: AGPL-3.0-or-later

//! The shortcuts in a real browser, next to those of the source (`original.ts`); `run.mjs` asks both the same.

use base::{Id, Str};
use serde_json::{json, Value};
use state::input::input_keybind::{CustomKeybindEntry, KeybindConfig};
use state::input::keybind_commands::KeybindCommand;
use state::input::keybind_utils::format_key_combo;
use state::navigation::navigation::{RouteParams, RouterLocation};
use state::slots::{CALL_FULLSCREEN, CALL_HIDES_TEXTAREA, INCOMING_CALL};
use state::{input_keybind, keybind_manager};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static LOG: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static NOW: RefCell<Value> = const { RefCell::new(Value::Null) };
}

fn now(name: &str) -> bool {
    NOW.with_borrow(|now| now[name] == true)
}

#[wasm_bindgen]
pub async fn boot() {
    view::dom::show_panics();
    host::storage::app().start().await;
    set("{}");
    INCOMING_CALL.fill(|()| now("ringing").then_some(Id(7)));
    CALL_FULLSCREEN.fill(|()| now("fullscreen"));
    CALL_HIDES_TEXTAREA.fill(|_| now("hides"));
    input_keybind().start();
    keybind_manager().init();
    for action in KeybindCommand::ALL {
        if action.is_in_relay() || !action.is_account() {
            keybind_manager().register(*action, move |asked| {
                let told = json!([action.as_str(), asked.press, asked.source_id, asked.shift_key]);
                LOG.with_borrow_mut(|log| log.push(told));
            });
        }
    }
    keybind_manager().suspend();
    keybind_manager().resume();
}

#[wasm_bindgen]
pub fn set(json: &str) {
    NOW.set(serde_json::from_str(json).unwrap_or_default());
    if now("keyboard") {
        ui_base::state::keyboard_mode().enter(false);
    } else {
        ui_base::state::keyboard_mode().exit();
    }
    let pathname: Str = if now("away") { "/login" } else { "/channels/@me" }.into();
    let location = RouterLocation { pathname, ..RouterLocation::default() };
    state::navigation().update_from_router(location, RouteParams { guild_id: Some(Id::ME), ..RouteParams::default() });
    input_keybind().unmute_actions(KeybindCommand::ALL.iter().copied());
    let muted = NOW.with_borrow(|now| now["muted"].as_str().and_then(KeybindCommand::parse));
    input_keybind().mute_actions(muted);
}

/// Own shortcuts as the settings would make them; answers their ids.
#[wasm_bindgen]
pub fn customs(json: &str) -> String {
    let keybinds = input_keybind();
    let asked: Value = serde_json::from_str(json).unwrap_or_default();
    view::rx::batch(|| {
        keybinds.reset_custom_keybinds();
        keybinds.set_disable_builtin_keybinds(asked["disableBuiltin"] == true);
        if keybinds.is_push_to_talk_enabled() != (asked["ptt"] == true) {
            keybinds.toggle_transmit_mode();
        }
        let mut ids = Vec::new();
        for wanted in asked["customs"].as_array().into_iter().flatten() {
            let id = keybinds.add_custom_keybind().id;
            let mut wanted = wanted.clone();
            wanted["id"] = json!(id);
            if let Ok(wanted) = serde_json::from_value::<CustomKeybindEntry>(wanted) {
                keybinds.update_custom_keybind(&id, |entry| *entry = wanted);
            }
            ids.push(id);
        }
        json!(ids).to_string()
    })
}

fn shown(config: &KeybindConfig) -> Value {
    json!({
        "action": config.action.as_str(),
        "label": config.label,
        "combo": config.combo,
        "text": format_key_combo(&config.combo, state::input::input_keybind::platform().mac),
        "section": format!("{:?}", config.section),
        "flags": [
            config.assignable,
            config.ignore_while_typing,
            config.allow_global,
            config.requires_keyboard_mode,
            config.requires_message_focus,
            config.informational_only,
            config.hide_from_defaults,
        ],
        "kind": config.defaults_shortcut_display_kind.map(|kind| format!("{kind:?}")),
        "editable": config.editable_focus_behavior.map(|behavior| format!("{behavior:?}")),
    })
}

/// Everything the settings and the hints ask the store.
#[wasm_bindgen]
pub fn answers() -> String {
    let keybinds = input_keybind();
    let each = KeybindCommand::ALL.iter().map(|action| {
        let in_relay = keybinds.get_default_by_action(*action).is_some();
        json!([
            action.as_str(),
            in_relay.then(|| shown(&keybinds.get_by_action(*action))),
            keybinds.get_active_combos_for_action(*action),
            keybinds.is_builtin_disabled(*action),
            keybinds.is_action_global(*action),
            keybinds.is_action_global_capable(*action),
        ])
    });
    json!({
        "each": each.collect::<Vec<_>>(),
        "defaults": keybinds.get_defaults().iter().map(shown).collect::<Vec<_>>(),
        "customs": *keybinds.get_custom_keybinds(),
        "modes": [keybinds.is_push_to_talk_effective(), keybinds.is_push_to_mute_effective(), keybinds.has_push_to_talk_keybind()],
    })
    .to_string()
}

#[wasm_bindgen]
pub fn suspend(yes: bool) {
    if yes {
        keybind_manager().suspend();
    } else {
        keybind_manager().resume();
    }
}

/// What the shortcuts were told since the last time.
#[wasm_bindgen]
pub fn told() -> String {
    Value::from(LOG.take()).to_string()
}
