// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/presence/state/LocalPresence.ts

use super::idle::idle;
use super::local_presence_intent::AccountPresenceIntent;
use crate::user::custom_status::{custom_status_to_key, normalize_custom_status, to_gateway_custom_status, CustomStatus};
use crate::user::user_settings::{normalize_status, user_settings};
use base::constants::status_constants::status_types;
use base::wire::{self, Field};
use base::Str;
use rx::Obs;

const ACCOUNT_PRESENCE_INTENT_MAX_AGE_MS: f64 = 60.0 * 1000.0;

pub struct LocalPresenceStore {
    status: Obs<Str>,
    since: Obs<f64>,
    afk: Obs<bool>,
    custom_status: Obs<Option<CustomStatus>>,
    restored_intent: Obs<Option<AccountPresenceIntent>>,
}
impl Default for LocalPresenceStore {
    fn default() -> Self {
        Self {
            status: Obs::new(status_types::ONLINE.into()),
            since: Obs::default(),
            afk: Obs::default(),
            custom_status: Obs::default(),
            restored_intent: Obs::default(),
        }
    }
}

rx::store!(pub fn local_presence() -> LocalPresenceStore = LocalPresenceStore::default(););

/// `Initialization.isStale`: what is shown comes from the last visit.
fn is_stale() -> bool {
    crate::initialization().is_stale()
}

/// Idle when the user is away, but only for who wants to be seen as online.
fn effective_status(chosen: Str, idle_since: f64) -> Str {
    if chosen == status_types::ONLINE && idle_since > 0.0 {
        return status_types::IDLE.into();
    }
    chosen
}

impl LocalPresenceStore {
    pub fn status(&self) -> Str {
        self.status.get()
    }
    pub fn since(&self) -> f64 {
        self.since.get()
    }
    pub fn afk(&self) -> bool {
        self.afk.get()
    }
    pub fn custom_status(&self) -> Option<CustomStatus> {
        self.custom_status.get()
    }

    pub fn update_presence(&self) {
        rx::batch(|| rx::untracked(|| self.work_out()));
    }

    fn work_out(&self) {
        let settings = user_settings();
        if settings.is_hydrated() {
            self.restored_intent.set(None);
        } else if let Some(intent) = self.restored_intent.get() {
            self.show(intent.status, intent.custom_status);
            return;
        } else if !is_stale() {
            self.status.set(status_types::INVISIBLE.into());
            self.since.set(0.0);
            self.afk.set(false);
            self.custom_status.set(None);
            return;
        }
        self.show(settings.status(), normalize_custom_status(settings.get_custom_status().as_ref()));
    }

    fn show(&self, chosen: Str, custom_status: Option<CustomStatus>) {
        let idle_since = idle().get_idle_since();
        idle().set_afk_timeout_ms(f64::from(user_settings().get_afk_timeout()) * 1000.0);
        self.custom_status.set(custom_status);
        self.status.set(effective_status(chosen, idle_since));
        self.since.set(idle_since);
        self.afk.set(idle().is_afk());
    }

    pub fn get_status(&self) -> Str {
        self.status.get()
    }

    pub fn get_presence(&self) -> wire::Presence {
        wire::Presence {
            status: Field::Is(self.status.get()),
            since: Field::Is(self.since.get() as u64),
            afk: Field::Is(self.afk.get()),
            mobile: Field::Is(false),
            custom_status: to_gateway_custom_status(self.custom_status.get().as_ref()).into(),
            ..Default::default()
        }
    }

    /// `None` while it is not known how the user wants to be seen.
    pub fn get_gateway_presence(&self) -> Option<wire::Presence> {
        (user_settings().is_hydrated() || self.restored_intent.with(Option::is_some)).then(|| self.get_presence())
    }

    pub fn handle_session_changing(&self, clear_restored_intent: bool) {
        rx::batch(|| {
            if clear_restored_intent {
                self.restored_intent.set(None);
            }
            user_settings().mark_session_changing();
            self.update_presence();
        });
    }

    pub fn capture_intent(&self) -> Option<AccountPresenceIntent> {
        let settings = user_settings();
        settings.is_hydrated().then(|| AccountPresenceIntent {
            status: settings.status(),
            status_resets_at: settings.get_status_resets_at(),
            status_resets_to: normalize_reset_status(settings.get_status_resets_to()),
            custom_status: normalize_custom_status(settings.get_custom_status().as_ref()),
            captured_at: base::time::now(),
        })
    }

    pub fn restore_intent(&self, intent: Option<&AccountPresenceIntent>) {
        rx::batch(|| {
            self.restored_intent.set(intent.filter(|intent| is_intent_fresh(intent)).map(normalize_intent));
            self.update_presence();
        });
    }

    pub fn presence_key(&self) -> Str {
        let bit = |on: bool| if on { '1' } else { '0' };
        let (hydrated, afk) = (bit(user_settings().is_hydrated()), bit(self.afk.get()));
        let custom_status = custom_status_to_key(self.custom_status.get().as_ref());
        format!("hydrated:{hydrated}|{}|{custom_status}|afk:{afk}|mobile:0", self.status.get()).into()
    }
}

fn normalize_reset_status(status: Option<Str>) -> Option<Str> {
    status.filter(|status| !status.is_empty()).map(|status| normalize_status(Some(&status)))
}

fn is_intent_fresh(intent: &AccountPresenceIntent) -> bool {
    (0.0..=ACCOUNT_PRESENCE_INTENT_MAX_AGE_MS).contains(&(base::time::now() - intent.captured_at))
}

fn normalize_intent(intent: &AccountPresenceIntent) -> AccountPresenceIntent {
    let resets_to = normalize_reset_status(intent.status_resets_to.clone());
    let is_expired = intent.status_resets_at.is_some_and(|at| at <= base::time::now());
    AccountPresenceIntent {
        status: if is_expired { resets_to.clone().unwrap_or(status_types::ONLINE.into()) } else { normalize_status(Some(&intent.status)) },
        status_resets_at: intent.status_resets_at.filter(|_| !is_expired),
        status_resets_to: resets_to.filter(|_| !is_expired),
        custom_status: normalize_custom_status(intent.custom_status.as_ref()),
        captured_at: intent.captured_at,
    }
}

pub fn start() {
    super::idle::start();
    let seen = || (idle().is_idle(), idle().is_afk(), is_stale());
    rx::reaction(seen, |_, _| local_presence().update_presence()).forever();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisible_until_the_settings_are_there() {
        let presence = local_presence();
        presence.update_presence();
        assert_eq!((presence.get_status().as_str(), presence.get_gateway_presence()), ("invisible", None));
        let settings = wire::UserSettings { status: Field::Is("dnd".into()), ..Default::default() };
        user_settings().update_user_settings(&settings, true);
        assert_eq!(presence.presence_key(), "hydrated:1|dnd||afk:0|mobile:0");
        assert_eq!(
            serde_json::to_string(&presence.get_gateway_presence()).unwrap(),
            r#"{"status":"dnd","since":0,"afk":false,"mobile":false,"custom_status":null}"#
        );
        let intent = presence.capture_intent();
        presence.handle_session_changing(true);
        assert_eq!(presence.get_status(), "invisible");
        presence.restore_intent(intent.as_ref());
        assert_eq!(presence.get_status(), "dnd");
    }

    #[test]
    fn a_status_that_ran_out_falls_back() {
        let now = base::time::now();
        let intent = AccountPresenceIntent {
            status: "dnd".into(),
            status_resets_at: Some(now - 1.0),
            status_resets_to: Some("idle".into()),
            custom_status: None,
            captured_at: now,
        };
        assert_eq!((normalize_intent(&intent).status.as_str(), normalize_intent(&intent).status_resets_at), ("idle", None));
        assert!(!is_intent_fresh(&AccountPresenceIntent { captured_at: now - 61_000.0, ..intent }));
        assert_eq!((effective_status("online".into(), 5.0).as_str(), effective_status("dnd".into(), 5.0).as_str()), ("idle", "dnd"));
    }
}
