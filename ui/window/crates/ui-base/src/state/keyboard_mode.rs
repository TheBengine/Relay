// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/state/KeyboardMode.tsx

use std::cell::RefCell;
use view::prelude::*;

rx::store!(pub fn keyboard_mode() -> KeyboardMode = KeyboardMode::default(););

/// Whether the user moves about with the keyboard: focus rings show, tooltips open on focus.
#[derive(Default)]
pub struct KeyboardMode {
    enabled: Obs<bool>,
    intro_seen: Obs<bool>,
    show_intro: RefCell<Option<Callback<(), bool>>>,
}

impl KeyboardMode {
    pub fn enabled(&self) -> bool {
        self.enabled.get()
    }
    pub fn intro_seen(&self) -> bool {
        self.intro_seen.get()
    }

    /// Opens the window that explains it; answers false when something else is open. Filled by its owner.
    pub fn on_show_intro(&self, show: impl Fn() -> bool + 'static) {
        self.show_intro.replace(Some(Callback::new(move |()| show())));
    }

    pub fn enter(&self, show_intro: bool) {
        self.enabled.set(true);
        if show_intro && !rx::untracked(|| self.intro_seen.get()) {
            let show = self.show_intro.borrow().clone();
            if show.is_some_and(|show| show.run()) {
                self.intro_seen.set(true);
            }
        }
    }
    pub fn exit(&self) {
        self.enabled.set(false);
    }
    /// Also what the account's synced settings say.
    pub fn set_intro_seen(&self, seen: bool) {
        self.intro_seen.set(seen);
    }
}
