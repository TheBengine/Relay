// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/Initialization.ts

use base::Str;
use rx::{batch, Obs};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InitializationState {
    #[default]
    Loading,
    Connecting,
    /// Shows what was there the last time.
    Stale,
    Ready,
    Error,
}

#[derive(Default)]
pub struct InitializationStore {
    state: Obs<InitializationState>,
    has_completed_initial_load: Obs<bool>,
    shows_restored_view: Obs<bool>,
    error: Obs<Option<Str>>,
}

impl InitializationStore {
    pub fn state(&self) -> InitializationState {
        self.state.get()
    }
    pub fn has_completed_initial_load(&self) -> bool {
        self.has_completed_initial_load.get()
    }
    pub fn shows_restored_view(&self) -> bool {
        self.shows_restored_view.get()
    }
    pub fn error(&self) -> Option<Str> {
        self.error.get()
    }
    pub fn is_ready(&self) -> bool {
        self.state() == InitializationState::Ready
    }
    pub fn is_stale(&self) -> bool {
        self.shows_restored_view()
    }
    pub fn has_error(&self) -> bool {
        self.state() == InitializationState::Error
    }
    pub fn can_navigate_to_protected_routes(&self) -> bool {
        matches!(self.state(), InitializationState::Ready | InitializationState::Stale)
    }

    pub fn set_loading(&self) {
        batch(|| {
            self.state.set(InitializationState::Loading);
            self.shows_restored_view.set(false);
            self.error.set(None);
        });
    }

    pub fn set_connecting(&self) {
        let restored = self.shows_restored_view.get_untracked();
        batch(|| {
            self.state.set(if restored { InitializationState::Stale } else { InitializationState::Connecting });
            self.error.set(None);
        });
    }

    /// Only before anything else was shown.
    pub fn set_stale(&self) -> bool {
        if self.state.get_untracked() != InitializationState::Loading || self.has_completed_initial_load.get_untracked() {
            return false;
        }
        batch(|| {
            self.state.set(InitializationState::Stale);
            self.shows_restored_view.set(true);
            self.error.set(None);
        });
        true
    }

    pub fn set_ready(&self) {
        batch(|| {
            self.state.set(InitializationState::Ready);
            self.has_completed_initial_load.set(true);
            self.shows_restored_view.set(false);
            self.error.set(None);
        });
    }

    pub fn set_error(&self, error: impl Into<Str>) {
        batch(|| {
            self.state.set(InitializationState::Error);
            self.error.set(Some(error.into()));
        });
    }

    pub fn reset(&self) {
        batch(|| {
            self.state.set(InitializationState::Loading);
            self.has_completed_initial_load.set(false);
            self.shows_restored_view.set(false);
            self.error.set(None);
        });
    }
}

rx::store!(pub fn initialization() -> InitializationStore = InitializationStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restored_view_stays_until_the_connection_is_ready() {
        let store = InitializationStore::default();
        assert!(store.set_stale() && !store.set_stale());
        store.set_connecting();
        assert!(store.is_stale() && store.can_navigate_to_protected_routes() && !store.is_ready());
        store.set_ready();
        assert!(!store.is_stale() && store.has_completed_initial_load());
        store.set_connecting();
        assert_eq!(store.state(), InitializationState::Connecting);
        store.set_loading();
        assert!(!store.set_stale(), "not once something was loaded");
        store.set_error("gone");
        assert!(store.has_error() && store.error().as_deref() == Some("gone"));
    }
}
