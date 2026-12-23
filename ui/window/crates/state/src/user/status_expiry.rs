// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/StatusExpiry.ts

use super::user_settings::user_settings;
use super::user_settings_commands;
use base::constants::status_constants::status_types;
use base::wire::{Field, UserSettings, When};
use base::{Id, Str};
use host::log::Logger;
use host::timers::Timer;
use rx::Obs;
use std::cell::RefCell;

static LOGGER: Logger = Logger::new("StatusExpiry");

#[derive(Default)]
pub struct StatusExpiryStore {
    active_user_id: Obs<Option<Id>>,
    timer: RefCell<Option<Timer>>,
}

rx::store!(pub fn status_expiry() -> StatusExpiryStore = StatusExpiryStore::default(););

fn update(status: Str, resets_at: Option<f64>, resets_to: Option<Str>, failed: &'static str) {
    let sent = user_settings_commands::update(UserSettings {
        status: Field::Is(status),
        status_resets_at: resets_at.map(When::from_ms).into(),
        status_resets_to: resets_to.into(),
        ..Default::default()
    });
    view::spawn(async move {
        if let Err(error) = sent.await {
            LOGGER.error(format!("{failed} {error:?}"));
        }
    });
}

impl StatusExpiryStore {
    pub fn active_user_id(&self) -> Option<Id> {
        self.active_user_id.get()
    }
    pub fn active_expires_at(&self) -> Option<f64> {
        user_settings().status_resets_at()
    }
    pub fn active_fallback_status(&self) -> Str {
        let known = [status_types::ONLINE, status_types::IDLE, status_types::DND, status_types::INVISIBLE];
        user_settings().status_resets_to().filter(|status| known.contains(&&**status)).unwrap_or(status_types::ONLINE.into())
    }

    /// `duration_ms`: `None` for good. `fallback_status`: online when not given.
    pub fn set_active_status_expiry(&self, status: Str, duration_ms: Option<f64>, fallback_status: Option<Str>) {
        match duration_ms {
            None => {
                self.clear_status_expiry();
                update(status, None, None, "Failed to update status:");
            }
            Some(ms) => {
                let fallback = fallback_status.unwrap_or(status_types::ONLINE.into());
                update(status, Some(base::time::now() + ms), Some(fallback), "Failed to update status with expiry:");
            }
        }
    }

    pub fn clear_status_expiry(&self) {
        self.timer.take();
    }

    pub fn handle_active_user_change(&'static self, user_id: Option<Id>) {
        self.active_user_id.set(user_id);
        self.schedule_timer();
    }

    fn schedule_timer(&'static self) {
        self.timer.take();
        let Some(expires_at) = self.active_expires_at() else { return };
        let delay = expires_at - base::time::now();
        if delay <= 0.0 {
            self.handle_expiry();
            return;
        }
        // Longer than a browser can wait (24 days): it looks again then.
        let timer = Timer::after(delay as i32, move || self.schedule_timer());
        self.timer.replace(Some(timer));
    }

    fn handle_expiry(&self) {
        update(self.active_fallback_status(), None, None, "Failed to revert status after expiry:");
    }
}

pub fn start() {
    let store = status_expiry();
    let user = || host::session::session().user_id();
    rx::untracked(|| store.handle_active_user_change(user()));
    rx::reaction(user, move |user_id, _| store.handle_active_user_change(user_id)).forever();
    let settings = user_settings();
    let seen = move || (settings.status_resets_at(), settings.status_resets_to(), settings.status());
    rx::reaction(seen, move |_, _| store.schedule_timer()).forever();
}
