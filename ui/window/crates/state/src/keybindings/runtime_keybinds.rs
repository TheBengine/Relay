// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/utils/RuntimeKeybinds.ts

use super::hook_shortcut_ids::hook_shortcut_id_for_action;
use crate::input::input_keybind::{CustomKeybindEntry, KeybindConfig};
use crate::input::keybind_commands::KeybindCommand;
use crate::input::keybind_resolution::{is_active_custom_keybind, key_combo_has_trigger_input};
use base::Str;
use std::collections::HashSet;
use std::ops::Deref;

/// A shortcut that listens: a default (no `id`) or one of the person's own.
#[derive(Clone, PartialEq, Debug)]
pub struct RuntimeKeybind {
    pub id: Option<Str>,
    pub config: KeybindConfig,
}
impl Deref for RuntimeKeybind {
    type Target = KeybindConfig;
    fn deref(&self) -> &KeybindConfig {
        &self.config
    }
}

impl RuntimeKeybind {
    pub fn source_id(&self) -> Str {
        source_id_for_keybind(self.id.as_ref(), self.action)
    }
    /// `hookShortcutIdForKeybind`
    pub fn hook_shortcut_id(&self) -> Option<String> {
        hook_shortcut_id_for_action(self.action, &self.combo)
    }
}

/// What lasts as long as the key is held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HoldAction {
    PushToTalk,
    PushToTalkPriority,
    PushToMute,
    PriorityVad,
}
impl HoldAction {
    pub const FOR_PTT_MODE: [HoldAction; 2] = [HoldAction::PushToTalk, HoldAction::PushToTalkPriority];
    pub const FOR_VOICE_ACTIVITY_MODE: [HoldAction; 2] = [HoldAction::PushToMute, HoldAction::PriorityVad];

    pub fn command(self) -> KeybindCommand {
        match self {
            HoldAction::PushToTalk => KeybindCommand::VoicePushToTalk,
            HoldAction::PushToTalkPriority => KeybindCommand::VoicePushToTalkPriority,
            HoldAction::PushToMute => KeybindCommand::VoicePushToMute,
            HoldAction::PriorityVad => KeybindCommand::VoicePriorityVad,
        }
    }
}

pub fn is_hold_action(action: KeybindCommand) -> bool {
    use KeybindCommand::*;
    matches!(action, VoicePushToTalk | VoicePushToTalkPriority | VoicePushToMute | VoicePriorityVad)
}

pub fn source_id_for_keybind(id: Option<&Str>, action: KeybindCommand) -> Str {
    match id {
        None => format!("default:{}", action.as_str()).into(),
        Some(id) => format!("custom:{id}").into(),
    }
}

pub fn gamepad_source_id_for_keybind(id: Option<&Str>, action: KeybindCommand) -> Str {
    match id {
        None => format!("gamepad:default:{}", action.as_str()).into(),
        Some(id) => format!("gamepad:{id}").into(),
    }
}

pub fn build_default_runtime_keybinds<'a>(
    defaults: impl Iterator<Item = &'a KeybindConfig>,
    overridden: &HashSet<KeybindCommand>,
) -> Vec<RuntimeKeybind> {
    defaults
        .filter(|config| !overridden.contains(&config.action))
        .filter(|config| config.combo.enabled != Some(false) && key_combo_has_trigger_input(&config.combo))
        .map(|config| RuntimeKeybind { id: None, config: config.clone() })
        .collect()
}

pub fn build_custom_runtime_keybinds(
    customs: &[CustomKeybindEntry],
    get_base: impl Fn(KeybindCommand) -> Option<KeybindConfig>,
) -> Vec<RuntimeKeybind> {
    let runtime = |custom: &CustomKeybindEntry| {
        let base = get_base(custom.command()?)?;
        Some(RuntimeKeybind { id: Some(custom.id.clone()), config: KeybindConfig { combo: custom.combo.clone(), ..base } })
    };
    customs.iter().filter(|custom| is_active_custom_keybind(custom)).filter_map(runtime).collect()
}
