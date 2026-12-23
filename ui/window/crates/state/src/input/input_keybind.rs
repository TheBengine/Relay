// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/InputKeybind.ts

use super::account_keybinds::account_keybinds;
use super::default_keybinds::{get_default_keybinds, Asked};
use super::global_shortcuts::global_shortcuts;
use super::hold_sources::HoldSources;
use super::keybind_commands::KeybindCommand;
use super::keybind_resolution::*;
use super::keybind_sync_codec::*;
use super::keyboard_shortcut_layout_utils::*;
use crate::keybindings::runtime_keybinds::HoldAction;
use base::Str;
use host::storage::{app, persist};
use rx::{batch, untracked, Computed, Obs, ObsSet};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::keybind_hint::KeyCombo;

const STORE_VERSION: u32 = 5;
const GLOBAL_DEFAULT_MIGRATION: &str = "Keybind:globalDefaultMigration:v1";
const DISABLE_MARKER_MIGRATION: &str = "Keybind:builtinDisableMarkerMigration:v1";
const CTRL_ALT_DEFAULTS: &str = "Keybind:ctrlAltDefaults:v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeybindSection {
    Defaults,
    Messages,
    Navigation,
    DragAndDrop,
    Chat,
    VoiceAndVideo,
    Accounts,
    Misc,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefaultsShortcutDisplayKind {
    AnyKey,
    SpaceOrEnter,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditableFocusShortcutBehavior {
    Allow,
    AllowWhenEmpty,
}

#[derive(Clone, PartialEq, Debug)]
pub struct KeybindConfig {
    pub action: KeybindCommand,
    pub label: Str,
    pub combo: KeyCombo,
    pub section: KeybindSection,
    pub assignable: bool,
    pub ignore_while_typing: bool,
    pub allow_global: bool,
    pub requires_keyboard_mode: bool,
    pub requires_message_focus: bool,
    pub informational_only: bool,
    pub hide_from_defaults: bool,
    pub defaults_shortcut_display_kind: Option<DefaultsShortcutDisplayKind>,
    pub editable_focus_behavior: Option<EditableFocusShortcutBehavior>,
}

impl KeybindConfig {
    pub fn new(action: KeybindCommand, label: Str, section: KeybindSection, combo: KeyCombo) -> Self {
        Self {
            action,
            label,
            combo,
            section,
            assignable: false,
            ignore_while_typing: false,
            allow_global: false,
            requires_keyboard_mode: false,
            requires_message_focus: false,
            informational_only: false,
            hide_from_defaults: false,
            defaults_shortcut_display_kind: None,
            editable_focus_behavior: None,
        }
    }
}

/// One of the person's own shortcuts, or with `combo.enabled: false` the mark that a default is off.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CustomKeybindEntry {
    pub id: Str,
    /// Kept as it is stored, also when this version does not know it.
    pub action: Option<Str>,
    pub combo: KeyCombo,
    pub enabled: bool,
}

impl CustomKeybindEntry {
    pub fn command(&self) -> Option<KeybindCommand> {
        KeybindCommand::parse(self.action.as_deref()?)
    }
    pub fn is_for(&self, action: KeybindCommand) -> bool {
        self.action.as_deref() == Some(action.as_str())
    }
    pub fn is_account(&self) -> bool {
        self.command().is_some_and(KeybindCommand::is_account)
    }

    fn unset(action: Option<KeybindCommand>) -> Self {
        let combo = KeyCombo { enabled: Some(true), global: Some(true), ..KeyCombo::default() };
        Self { id: generate_custom_keybind_id(), action: action.map(Str::from), combo, enabled: true }
    }
    fn disable_marker(action: Str, global: Option<bool>, id: Str) -> Self {
        Self { id, action: Some(action), combo: KeyCombo { enabled: Some(false), global, ..KeyCombo::default() }, enabled: true }
    }
}

/// What cannot be read as a shortcut is left out.
pub(crate) fn read_entries(json: &str) -> serde_json::Result<Vec<CustomKeybindEntry>> {
    let stored: serde_json::Value = serde_json::from_str(json)?;
    let entries = stored.as_array().into_iter().flatten();
    Ok(entries.filter_map(|entry| CustomKeybindEntry::deserialize(entry).ok()).collect())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum TransmitMode {
    #[default]
    #[serde(rename = "voice_activity")]
    VoiceActivity,
    #[serde(rename = "voice_push_to_talk")]
    PushToTalk,
}
impl TransmitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            TransmitMode::VoiceActivity => "voice_activity",
            TransmitMode::PushToTalk => "voice_push_to_talk",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Platform {
    /// `isApplePlatform`
    pub apple: bool,
    /// `isNativeMacOS`
    pub mac: bool,
    pub linux: bool,
}

#[cfg(target_arch = "wasm32")]
pub fn platform() -> Platform {
    use ui::utils::platform_helpers::{is_apple_platform, native_platform, NativePlatform};
    thread_local! {
        static PLATFORM: Platform = Platform {
            apple: is_apple_platform(),
            mac: native_platform() == NativePlatform::MacOs,
            linux: native_platform() == NativePlatform::Linux,
        };
    }
    PLATFORM.with(|platform| *platform)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn platform() -> Platform {
    Platform::default()
}

/// Whether the server says that it is its owner's own; Relay's always does.
fn is_self_hosted() -> bool {
    host::instance::document().is_some_and(|document| document["features"]["self_hosted"] == true)
}

type Listed = Rc<Vec<KeybindConfig>>;

/// Every shortcut: the defaults, the person's own, and how the microphone is opened.
pub struct InputKeybindStore {
    custom: Obs<Vec<CustomKeybindEntry>>,
    transmit_mode: Obs<TransmitMode>,
    push_to_talk_held: Obs<bool>,
    push_to_mute_held: Obs<bool>,
    priority_speaker_held: Obs<bool>,
    release_delay: Obs<f64>,
    sync_across_devices: Obs<bool>,
    disable_builtin: Obs<bool>,
    keeps_ctrl_alt_defaults: Obs<bool>,
    muted: ObsSet<KeybindCommand>,
    initialized: Cell<bool>,
    overlay: Obs<KeyCombo>,
    start_dm_call: Obs<KeyCombo>,
    hold_sources: HoldSources,
    voice_activity_denied: Obs<Option<Resolver>>,
    push_synced: RefCell<Option<Rc<dyn Fn(KeybindSettings)>>>,
    every: Computed<Listed>,
    defaults: Computed<Listed>,
    runtime_defaults: Computed<Listed>,
    effective_custom: Computed<Rc<Vec<CustomKeybindEntry>>>,
}

#[derive(Clone)]
struct Resolver(Rc<dyn Fn() -> bool>);
impl PartialEq for Resolver {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

rx::store!(pub fn input_keybind() -> InputKeybindStore = InputKeybindStore::new(););

fn only(listed: &Listed, wanted: impl Fn(&KeybindConfig) -> bool) -> Listed {
    Rc::new(listed.iter().filter(|config| wanted(config)).cloned().collect())
}

impl InputKeybindStore {
    fn new() -> Self {
        Self {
            custom: Obs::default(),
            transmit_mode: Obs::default(),
            push_to_talk_held: Obs::default(),
            push_to_mute_held: Obs::default(),
            priority_speaker_held: Obs::default(),
            release_delay: Obs::new(DEFAULT_RELEASE_DELAY_MS),
            sync_across_devices: Obs::default(),
            disable_builtin: Obs::default(),
            keeps_ctrl_alt_defaults: Obs::new(platform().apple),
            muted: ObsSet::new(),
            initialized: Cell::default(),
            overlay: Obs::new(default_overlay_combo()),
            start_dm_call: Obs::new(default_start_dm_call_combo()),
            hold_sources: HoldSources::default(),
            voice_activity_denied: Obs::new(None),
            push_synced: RefCell::default(),
            every: Computed::new(|| {
                let store = input_keybind();
                Rc::new(get_default_keybinds(&Asked {
                    on: platform(),
                    overlay: store.overlay.get(),
                    start_dm_call: store.start_dm_call.get(),
                    ctrl_alt: store.keeps_ctrl_alt_defaults.get(),
                    self_hosted: is_self_hosted(),
                }))
            }),
            defaults: Computed::new(|| input_keybind().every.with(|every| only(every, |config| config.action.is_in_relay()))),
            runtime_defaults: Computed::new(|| input_keybind().defaults.with(|all| only(all, |config| !config.informational_only))),
            effective_custom: Computed::new(|| {
                let mut all = input_keybind().custom.get();
                all.retain(|entry| !entry.is_account());
                all.extend(account_keybinds().entries());
                Rc::new(all)
            }),
        }
    }

    pub(crate) fn start(&'static self) {
        persist("Keybind")
            .custom(
                "customKeybinds",
                || input_keybind().custom.with(|custom| serde_json::to_string(custom).ok()),
                |json| {
                    input_keybind().custom.set(read_entries(json)?);
                    Ok(())
                },
                || input_keybind().custom.set(Vec::new()),
            )
            .field("transmitMode", &self.transmit_mode)
            .field("pushToTalkReleaseDelay", &self.release_delay)
            .field("syncAcrossDevices", &self.sync_across_devices)
            .field("disableBuiltinKeybinds", &self.disable_builtin)
            .version(STORE_VERSION)
            .sync_across_tabs()
            .start();
        account_keybinds().start();
        self.initialize();
    }

    /// `setI18n`: what older versions stored becomes what this one expects, once per computer.
    fn initialize(&self) {
        if self.initialized.replace(true) {
            return;
        }
        batch(|| {
            untracked(|| {
                self.adopt_ctrl_alt_defaults_decision();
                self.migrate_global_capable_keybinds_to_global();
                self.migrate_empty_custom_keybinds_to_builtin_disable_markers();
                let custom = self.custom.get();
                account_keybinds().adopt(custom.into_iter().filter(CustomKeybindEntry::is_account).collect());
            })
        });
    }

    fn adopt_ctrl_alt_defaults_decision(&self) {
        let is_set = |key| app().get(key).is_some_and(|value| value == "1");
        let keeps = match app().get(CTRL_ALT_DEFAULTS) {
            Some(decision) => decision == "1",
            None => {
                let used_before = is_set(GLOBAL_DEFAULT_MIGRATION);
                app().set(CTRL_ALT_DEFAULTS, if used_before { "1" } else { "0" });
                used_before
            }
        };
        self.keeps_ctrl_alt_defaults.set(platform().apple || keeps);
    }

    fn migrate_global_capable_keybinds_to_global(&self) {
        if app().get(GLOBAL_DEFAULT_MIGRATION).is_some_and(|value| value == "1") {
            return;
        }
        let mut custom = self.custom.get();
        for entry in &mut custom {
            if entry.command().is_some_and(|action| self.is_action_global_capable(action)) {
                entry.combo.global = Some(true);
            }
        }
        self.custom.set(custom);
        app().set(GLOBAL_DEFAULT_MIGRATION, "1");
    }

    fn migrate_empty_custom_keybinds_to_builtin_disable_markers(&self) {
        if app().get(DISABLE_MARKER_MIGRATION).is_some_and(|value| value == "1") {
            return;
        }
        let custom = self.custom.get();
        let is_active = |action| custom.iter().any(|entry| entry.is_for(action) && is_active_custom_keybind(entry));
        let mut marked = Vec::new();
        let mut migrated = Vec::new();
        for entry in &custom {
            let action = entry.command().filter(|action| {
                !key_combo_has_trigger_input(&entry.combo)
                    && !is_active(*action)
                    && self
                        .get_default_by_action(*action)
                        .is_some_and(|base| !base.hide_from_defaults && key_combo_has_trigger_input(&base.combo))
            });
            match action {
                None => migrated.push(entry.clone()),
                Some(action) if marked.contains(&action) => {}
                Some(action) => {
                    marked.push(action);
                    migrated.push(CustomKeybindEntry::disable_marker(action.into(), entry.combo.global, entry.id.clone()));
                }
            }
        }
        if !marked.is_empty() {
            self.custom.set(migrated);
        }
        app().set(DISABLE_MARKER_MIGRATION, "1");
    }

    /// Asks the browser what the keys write.
    pub async fn refresh_keyboard_shortcut_layout(&self) {
        if let Ok(Some(combos)) = get_keyboard_layout_default_combos_for_current_layout().await {
            batch(|| {
                self.overlay.set(combos.keyboard_shortcuts_overlay);
                self.start_dm_call.set(combos.start_dm_call);
            });
        }
    }

    pub fn use_keyboard_shortcuts_overlay_fallback(&self) {
        self.overlay.set(shifted_slash_overlay_combo());
    }

    pub fn get_defaults(&self) -> Listed {
        self.defaults.get()
    }

    pub fn get_default_by_action(&self, action: KeybindCommand) -> Option<KeybindConfig> {
        self.defaults.with(|all| all.iter().find(|config| config.action == action).cloned())
    }

    fn customs_for(&self, action: KeybindCommand) -> Vec<CustomKeybindEntry> {
        self.effective_custom.with(|all| all.iter().filter(|entry| entry.is_for(action)).cloned().collect())
    }

    pub fn get_active_combos_for_action(&self, action: KeybindCommand) -> Vec<KeyCombo> {
        get_active_combos_for_resolved_action(self.get_default_by_action(action).as_ref(), &self.customs_for(action))
    }

    pub fn has_active_binding_for(&self, action: KeybindCommand) -> bool {
        !self.get_active_combos_for_action(action).is_empty()
    }

    pub fn get_defaults_for_runtime_dispatch(&self) -> Listed {
        self.runtime_defaults.get()
    }

    pub fn get_custom_keybinds(&self) -> Rc<Vec<CustomKeybindEntry>> {
        self.effective_custom.get()
    }

    fn append_custom_keybind(&self, entry: CustomKeybindEntry) {
        if entry.is_account() {
            account_keybinds().add(entry);
        } else {
            self.custom.update(|custom| custom.push(entry));
        }
    }

    pub fn add_custom_keybind(&self) -> CustomKeybindEntry {
        let entry = CustomKeybindEntry::unset(None);
        self.append_custom_keybind(entry.clone());
        entry
    }

    pub fn remove_custom_keybind(&self, id: &str) {
        if untracked(|| account_keybinds().has_entry(id)) {
            account_keybinds().remove(id);
        } else {
            self.custom.update(|custom| custom.retain(|entry| entry.id != id));
        }
    }

    /// `updateCustomKeybind`; it moves to or from the shortcuts of all accounts when its action says so.
    pub fn update_custom_keybind(&self, id: &str, change: impl FnOnce(&mut CustomKeybindEntry)) {
        let of_accounts = untracked(|| account_keybinds().get(id));
        let was_account = of_accounts.is_some();
        let own = || untracked(|| self.custom.with(|custom| custom.iter().find(|entry| entry.id == id).cloned()));
        let Some(mut next) = of_accounts.or_else(own) else { return };
        change(&mut next);
        batch(|| match (was_account, next.is_account()) {
            (true, true) => account_keybinds().replace(next),
            (false, false) => self.custom.update(|custom| {
                if let Some(entry) = custom.iter_mut().find(|entry| entry.id == id) {
                    *entry = next;
                }
            }),
            _ => {
                self.remove_custom_keybind(id);
                self.append_custom_keybind(next);
            }
        });
    }

    pub fn update_custom_keybind_combo(&self, id: &str, combo: KeyCombo) {
        self.update_custom_keybind(id, |entry| entry.combo = combo);
    }

    pub fn add_custom_keybind_for_action(&self, action: KeybindCommand) -> CustomKeybindEntry {
        let entry = CustomKeybindEntry::unset(Some(action));
        self.append_custom_keybind(entry.clone());
        entry
    }

    fn remove_where(&self, action: KeybindCommand, gone: impl Fn(&CustomKeybindEntry) -> bool) {
        if action.is_account() {
            account_keybinds().remove_where(gone);
        } else {
            self.custom.update(|custom| custom.retain(|entry| !gone(entry)));
        }
    }

    pub fn remove_custom_keybinds_for_action(&self, action: KeybindCommand) {
        self.remove_where(action, |entry| entry.is_for(action));
    }

    pub fn is_builtin_disabled(&self, action: KeybindCommand) -> bool {
        self.effective_custom.with(|all| all.iter().any(|entry| entry.is_for(action) && is_builtin_disable_marker(entry)))
    }

    pub fn disable_builtin_for_action(&self, action: KeybindCommand) {
        if untracked(|| self.is_builtin_disabled(action)) {
            return;
        }
        let global = untracked(|| self.get_default_by_action(action)).and_then(|config| config.combo.global);
        self.append_custom_keybind(CustomKeybindEntry::disable_marker(action.into(), global, generate_custom_keybind_id()));
    }

    pub fn enable_builtin_for_action(&self, action: KeybindCommand) {
        self.remove_where(action, |entry| entry.is_for(action) && is_builtin_disable_marker(entry));
    }

    pub fn set_custom_keybind_action(&self, id: &str, action: Option<KeybindCommand>) {
        self.update_custom_keybind(id, |entry| entry.action = action.map(Str::from));
    }

    pub fn set_custom_keybind_enabled(&self, id: &str, enabled: bool) {
        self.update_custom_keybind(id, |entry| entry.enabled = enabled);
    }

    pub fn reset_custom_keybinds(&self) {
        batch(|| {
            account_keybinds().reset();
            self.custom.set(Vec::new());
        });
    }

    pub fn get_sync_across_devices(&self) -> bool {
        self.sync_across_devices.get()
    }

    pub fn get_disable_builtin_keybinds(&self) -> bool {
        self.disable_builtin.get()
    }

    pub fn set_disable_builtin_keybinds(&self, value: bool) {
        self.disable_builtin.set(value);
    }

    pub fn set_sync_across_devices(&self, value: bool) {
        if value {
            let push = self.push_synced.borrow().clone();
            if let Some(push) = push {
                push(untracked(|| self.synced_settings()));
            }
        }
        self.sync_across_devices.set(value);
    }

    /// Who writes the synced preference `keybinds` when the person turns syncing on.
    pub fn on_push_synced(&self, push: impl Fn(KeybindSettings) + 'static) {
        self.push_synced.replace(Some(Rc::new(push)));
    }

    /// `toMessage`: the synced preference `keybinds`; it counts while [`Self::get_sync_across_devices`].
    pub fn synced_settings(&self) -> KeybindSettings {
        self.custom.with(|custom| to_synced_keybind_settings(custom, self.transmit_mode.get(), self.release_delay.get()))
    }

    /// `applyMessage`
    pub fn apply_synced(&self, message: KeybindSettings) {
        let present = untracked(|| self.custom.get());
        let is_marker = |id: &Str| present.iter().any(|entry| entry.id == *id && is_builtin_disable_marker(entry));
        let customs = message.custom_keybinds.into_iter().map(from_synced_custom_keybind).map(|entry| match &entry.action {
            Some(action) if is_marker(&entry.id) && !key_combo_has_trigger_input(&entry.combo) => {
                CustomKeybindEntry::disable_marker(action.clone(), entry.combo.global, entry.id)
            }
            _ => entry,
        });
        batch(|| {
            self.custom.set(customs.collect());
            self.transmit_mode.set(normalize_transmit_mode(message.transmit_mode.as_deref()));
            self.set_push_to_talk_release_delay(message.push_to_talk_release_delay_ms.unwrap_or(DEFAULT_RELEASE_DELAY_MS));
        });
    }

    pub fn get_primary_custom_keybind(&self, action: KeybindCommand) -> Option<CustomKeybindEntry> {
        self.customs_for(action).into_iter().find(|entry| !is_builtin_disable_marker(entry))
    }

    pub fn set_primary_custom_keybind_combo(&self, action: KeybindCommand, combo: KeyCombo) -> CustomKeybindEntry {
        if let Some(existing) = untracked(|| self.get_primary_custom_keybind(action)) {
            self.update_custom_keybind_combo(&existing.id, combo.clone());
            return CustomKeybindEntry { combo, ..existing };
        }
        let combo = KeyCombo { enabled: Some(true), global: combo.global.or(Some(true)), ..combo };
        let created = CustomKeybindEntry { combo, ..CustomKeybindEntry::unset(Some(action)) };
        self.append_custom_keybind(created.clone());
        created
    }

    pub fn is_action_global_capable(&self, action: KeybindCommand) -> bool {
        self.get_default_by_action(action).is_some_and(|config| config.allow_global)
    }

    fn primary_combo(&self, action: KeybindCommand) -> Option<KeyCombo> {
        let own = self.get_primary_custom_keybind(action).map(|entry| entry.combo);
        own.or_else(|| self.get_default_by_action(action).map(|config| config.combo))
    }

    pub fn is_action_global(&self, action: KeybindCommand) -> bool {
        self.primary_combo(action).is_some_and(|combo| combo.global == Some(true))
    }

    pub fn set_action_global(&self, action: KeybindCommand, global: bool) {
        let combo = untracked(|| self.primary_combo(action)).unwrap_or_default();
        self.set_primary_custom_keybind_combo(action, KeyCombo { global: Some(global), ..combo });
    }

    pub fn transmit_mode(&self) -> TransmitMode {
        self.transmit_mode.get()
    }

    pub fn set_transmit_mode(&self, mode: TransmitMode) {
        self.transmit_mode.set(mode);
    }

    pub fn toggle_transmit_mode(&self) {
        self.set_transmit_mode(match self.transmit_mode.get_untracked() {
            TransmitMode::PushToTalk => TransmitMode::VoiceActivity,
            TransmitMode::VoiceActivity => TransmitMode::PushToTalk,
        });
    }

    pub fn is_push_to_talk_enabled(&self) -> bool {
        self.transmit_mode.get() == TransmitMode::PushToTalk
    }

    pub fn push_to_talk_held(&self) -> bool {
        self.push_to_talk_held.get()
    }

    pub fn set_push_to_talk_held(&self, held: bool) {
        self.push_to_talk_held.set(held);
    }

    pub fn has_push_to_talk_keybind(&self) -> bool {
        [KeybindCommand::VoicePushToTalk, KeybindCommand::VoicePushToTalkPriority]
            .into_iter()
            .any(|action| self.has_active_binding_for(action) || global_shortcuts().is_portal_action_assigned(action))
    }

    /// Whether the channel of the call lets nobody talk without a key; the call's owner answers.
    pub fn set_voice_activity_denied_resolver(&self, resolver: impl Fn() -> bool + 'static) {
        self.voice_activity_denied.set(Some(Resolver(Rc::new(resolver))));
    }

    pub fn is_push_to_talk_required(&self) -> bool {
        self.voice_activity_denied.get().is_some_and(|resolver| (resolver.0)())
    }

    pub fn is_push_to_talk_effective(&self) -> bool {
        self.is_push_to_talk_required() || (self.is_push_to_talk_enabled() && self.has_push_to_talk_keybind())
    }

    pub fn push_to_talk_release_delay(&self) -> f64 {
        self.release_delay.get()
    }

    pub fn set_push_to_talk_release_delay(&self, delay_ms: f64) {
        self.release_delay.set(clamp_release_delay(delay_ms));
    }

    pub fn press_hold_source(&self, action: HoldAction, source: &Str) -> bool {
        let activated = self.hold_sources.press(action, source);
        self.priority_speaker_held.set(self.hold_sources.priority_speaker_held());
        activated
    }

    pub fn release_hold_source(&self, action: HoldAction, source: &Str, released: impl FnOnce() + 'static) {
        self.hold_sources.release(action, source, self.release_delay.get_untracked(), released);
        self.priority_speaker_held.set(self.hold_sources.priority_speaker_held());
    }

    pub fn priority_speaker_held(&self) -> bool {
        self.priority_speaker_held.get()
    }

    pub fn reset_push_to_talk_state(&self) {
        self.hold_sources.reset_push_to_talk();
        self.push_to_talk_held.set(false);
        self.priority_speaker_held.set(self.hold_sources.priority_speaker_held());
    }

    pub fn push_to_mute_held(&self) -> bool {
        self.push_to_mute_held.get()
    }

    pub fn set_push_to_mute_held(&self, held: bool) {
        self.push_to_mute_held.set(held);
    }

    pub fn has_push_to_mute_keybind(&self) -> bool {
        let action = KeybindCommand::VoicePushToMute;
        self.has_active_binding_for(action) || global_shortcuts().is_portal_action_assigned(action)
    }

    pub fn is_push_to_mute_effective(&self) -> bool {
        !self.is_push_to_talk_effective() && self.has_push_to_mute_keybind()
    }

    pub fn reset_push_to_mute_state(&self) {
        self.hold_sources.reset_push_to_mute();
        self.push_to_mute_held.set(false);
        self.priority_speaker_held.set(self.hold_sources.priority_speaker_held());
    }

    pub fn mute_actions(&self, actions: impl IntoIterator<Item = KeybindCommand>) {
        batch(|| actions.into_iter().for_each(|action| self.muted.insert(action)));
    }

    pub fn unmute_actions(&self, actions: impl IntoIterator<Item = KeybindCommand>) {
        batch(|| {
            for action in actions {
                self.muted.remove(&action);
            }
        });
    }

    pub fn is_action_muted(&self, action: KeybindCommand) -> bool {
        self.muted.contains(&action)
    }

    /// The shortcut as it is shown: the person's first own keys, or the default ones. Without keys for what Relay left out.
    pub fn get_by_action(&self, action: KeybindCommand) -> KeybindConfig {
        if let Some(base) = self.get_default_by_action(action) {
            return get_display_keybind_for_resolved_action(&base, &self.customs_for(action));
        }
        let left_out = self.every.with(|every| every.iter().find(|config| config.action == action).cloned());
        let nothing = || KeybindConfig::new(action, action.into(), KeybindSection::Misc, KeyCombo::default());
        KeybindConfig { combo: KeyCombo::default(), ..left_out.unwrap_or_else(nothing) }
    }
}
