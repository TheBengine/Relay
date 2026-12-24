// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/KeybindManager.ts

//! Hears every key, mouse button and gamepad button of the window and does what the shortcut says.
//!
//! What the source does for shortcuts outside of the window is not here: the present window cannot do it either.

use super::combokeys::Combokeys;
use super::hold_bindings::HoldBinding;
use super::keybind_scope_utils::*;
use super::push_to_talk_mode_reconcile::react_to_push_to_talk_mode_changes;
use super::runtime_keybinds::*;
use crate::input::input_keybind::input_keybind;
use crate::input::keybind_commands::KeybindCommand;
use crate::input::keybind_resolution::get_suppressed_builtin_actions;
use crate::slots::{CALL_FULLSCREEN, CALL_HIDES_TEXTAREA, VOICE_COMMAND, VoiceCommand};
use crate::{channels, navigation, selected_channel, selected_guild, Channel, Message};
use base::{Id, Str};
use host::timers::Timer;
use indexmap::IndexMap;
use rx::{autorun, reaction, untracked, Computed, Disposer};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use view::Listener;

/// What a shortcut is told.
#[derive(Clone, Default)]
pub struct KeybindPress {
    /// Otherwise it was let go.
    pub press: bool,
    pub source_id: Str,
    pub shift_key: bool,
    pub focused_message: Option<Rc<Message>>,
    pub focused_channel: Option<Rc<Channel>>,
}
pub type KeybindHandler = Rc<dyn Fn(&KeybindPress)>;

pub struct KeybindManager {
    pub(super) handlers: RefCell<HashMap<KeybindCommand, KeybindHandler>>,
    initialized: Cell<bool>,
    manual_suspend_count: Cell<u32>,
    pub(super) route_suspended: Cell<bool>,
    disposers: RefCell<Vec<Disposer>>,
    pub(super) combokeys: RefCell<Option<Combokeys>>,
    pub(super) active_local_presses: RefCell<HashSet<String>>,
    pub(super) keyboard_listeners: RefCell<Vec<Listener>>,
    pub(super) editable_listeners: RefCell<Vec<Listener>>,
    pub(super) mouse_listeners: RefCell<Vec<Listener>>,
    pub(super) hold_bindings: RefCell<Rc<[HoldBinding]>>,
    pub(super) hold_listeners: RefCell<Vec<Listener>>,
    pub(super) gamepad_poll: RefCell<Option<Timer>>,
    pub(super) gamepad_listeners: RefCell<Vec<Listener>>,
    pub(super) gamepad_shortcuts: RefCell<IndexMap<String, (RuntimeKeybind, bool)>>,
    resolved: Computed<Rc<Vec<RuntimeKeybind>>>,
}

rx::store!(pub fn keybind_manager() -> KeybindManager = KeybindManager::new(););

fn resolve_keybinds() -> Rc<Vec<RuntimeKeybind>> {
    let keybinds = input_keybind();
    let only_accounts = keybinds.get_disable_builtin_keybinds();
    let defaults = keybinds.get_defaults_for_runtime_dispatch();
    let customs = keybinds.get_custom_keybinds();
    let wanted = defaults.iter().filter(|entry| !only_accounts || entry.action.is_account());
    let mut resolved = build_default_runtime_keybinds(wanted, &get_suppressed_builtin_actions(&customs));
    resolved.extend(build_custom_runtime_keybinds(&customs, |action| keybinds.get_default_by_action(action)));
    Rc::new(resolved)
}

impl KeybindManager {
    fn new() -> Self {
        Self {
            handlers: RefCell::default(),
            initialized: Cell::default(),
            manual_suspend_count: Cell::default(),
            route_suspended: Cell::default(),
            disposers: RefCell::default(),
            combokeys: RefCell::default(),
            active_local_presses: RefCell::default(),
            keyboard_listeners: RefCell::default(),
            editable_listeners: RefCell::default(),
            mouse_listeners: RefCell::default(),
            hold_bindings: RefCell::new(Rc::new([])),
            hold_listeners: RefCell::default(),
            gamepad_poll: RefCell::default(),
            gamepad_listeners: RefCell::default(),
            gamepad_shortcuts: RefCell::default(),
            resolved: Computed::new(resolve_keybinds),
        }
    }

    pub fn current_channel_id(&self) -> Option<Id> {
        selected_channel().current_channel_id()
    }

    pub fn current_guild_id(&self) -> Option<Id> {
        selected_guild().selected_guild_id()
    }

    pub(super) fn resolved_keybinds(&self) -> Rc<Vec<RuntimeKeybind>> {
        self.resolved.get()
    }

    /// From when the window is shown until [`Self::destroy`].
    pub fn init(&'static self) {
        if self.initialized.replace(true) {
            return;
        }
        self.combokeys.replace(Some(Combokeys::new()));
        super::message_handlers::register_message_handlers(self);
        super::default_handlers::register_default_keybind_handlers(self);
        view::spawn(input_keybind().refresh_keyboard_shortcut_layout());
        self.route_suspended.set(!is_app_route(&untracked(|| navigation().pathname())));
        self.refresh_local_shortcuts();
        let shortcuts = reaction(|| self.resolved_keybinds(), |_, _| self.refresh_local_shortcuts());
        let mode = react_to_push_to_talk_mode_changes(|| VOICE_COMMAND.call(VoiceCommand::PushToTalkModeChanged));
        self.apply_hold_bindings(untracked(|| self.build_hold_bindings()));
        let holds = reaction(|| self.build_hold_bindings(), |bindings, _| self.apply_hold_bindings(bindings.clone()));
        let route = autorun(|| {
            let suspended = !is_app_route(&navigation().pathname());
            untracked(|| self.set_route_suspended(suspended));
        });
        self.disposers.replace(vec![shortcuts, mode, holds, route]);
    }

    pub fn destroy(&self) {
        if !self.initialized.replace(false) {
            return;
        }
        self.disposers.take().into_iter().for_each(Disposer::dispose);
        self.detach_local_hold_listener();
        self.keyboard_listeners.take();
        self.mouse_listeners.take();
        self.editable_listeners.take();
        self.stop_gamepad_polling();
        self.hold_bindings.replace(Rc::new([]));
        self.active_local_presses.take();
        self.handlers.take();
        self.combokeys.take();
    }

    pub(super) fn is_initialized(&self) -> bool {
        self.initialized.get()
    }

    pub fn register(&self, action: KeybindCommand, handler: impl Fn(&KeybindPress) + 'static) {
        self.handlers.borrow_mut().insert(action, Rc::new(handler));
    }

    pub(super) fn handler(&self, action: KeybindCommand) -> Option<KeybindHandler> {
        self.handlers.borrow().get(&action).cloned()
    }

    /// While a new shortcut is recorded, or something covers the window. Counted: each needs its [`Self::resume`].
    pub fn suspend(&self) {
        self.manual_suspend_count.set(self.manual_suspend_count.get() + 1);
        self.reset_combokeys();
        self.detach_local_hold_listener();
        self.release_gamepad_hold_bindings();
        self.editable_listeners.take();
    }

    pub fn resume(&'static self) {
        self.manual_suspend_count.set(self.manual_suspend_count.get().saturating_sub(1));
        if !self.is_suspended() {
            untracked(|| {
                self.refresh_local_shortcuts();
                self.apply_hold_bindings(self.build_hold_bindings());
            });
        }
    }

    pub fn is_suspended(&self) -> bool {
        self.manual_suspend_count.get() > 0
    }

    pub(super) fn reset_combokeys(&self) {
        if let Some(combokeys) = &*self.combokeys.borrow() {
            combokeys.reset();
        }
    }

    fn set_route_suspended(&'static self, value: bool) {
        if self.route_suspended.replace(value) == value {
            return;
        }
        if value {
            self.reset_combokeys();
            self.detach_local_hold_listener();
            self.release_gamepad_hold_bindings();
            self.editable_listeners.take();
        }
        if !self.is_suspended() {
            self.refresh_local_shortcuts();
            if self.hold_listeners.borrow().is_empty() && self.has_local_hold_bindings() {
                self.attach_local_hold_listener();
            }
        }
    }

    pub(super) fn is_action_allowed_for_current_view(&self, action: KeybindCommand) -> bool {
        if self.route_suspended.get() || self.is_compact_call_textarea_action_blocked(action) {
            return false;
        }
        is_keybind_allowed_during_voice_call_fullscreen(action) || !(CALL_FULLSCREEN.is_filled() && CALL_FULLSCREEN.call(()))
    }

    fn is_compact_call_textarea_action_blocked(&self, action: KeybindCommand) -> bool {
        if !is_compact_call_textarea_action(action) || !CALL_HIDES_TEXTAREA.is_filled() {
            return false;
        }
        let channel = self.current_channel_id().and_then(|id| channels().get_channel(id));
        channel.is_some_and(|channel| (channel.is_voice_like() || channel.is_private()) && CALL_HIDES_TEXTAREA.call(channel.id))
    }

    /// The end of a mouse or gamepad shortcut's way.
    pub(super) fn fire_shortcut_handler(&self, binding: &RuntimeKeybind, press: KeybindPress) {
        if self.is_suspended()
            || !self.is_action_allowed_for_current_view(binding.action)
            || (press.press && super::modal_suppression::should_suppress_shortcut_for_fullscreen_media(None))
            || input_keybind().is_action_muted(binding.action)
        {
            return;
        }
        if let Some(handler) = self.handler(binding.action) {
            handler(&press);
        }
    }
}

/// The page that takes over an account from a browser (`isAccountHandoffArrival`) does not exist in Relay.
fn is_app_route(pathname: &str) -> bool {
    pathname.starts_with("/channels/")
}
