// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserSettings.ts: the synced preferences.
//
// What is changed here is "dirty" until the server has it, is kept on this computer meanwhile, and wins over what arrives.
// One request is on its way at a time; what changed during it is sent after it. For a minute after it, something else that
// arrives may be older and does not count, unless the field knows how to lay both together.

use super::{user_settings, UserSettingsStore, LOGGER, USER_SETTINGS};
use base::constants::api_error_codes::api_error_codes;
use base::wire::{self, Field as WireField};
use base::Str;
use host::http::{self, Error};
use host::storage::app;
use host::synced::synced_field::Pushed;
use host::synced::synced_preferences_codec::{decode_synced_preferences_lenient, encode_synced_preferences, synced_preferences_base_hash};
use host::synced::synced_preferences_engine::{
    changed_synced_preference_fields, merge_incoming_synced_preferences, synced_preferences_equal, synced_preferences_field,
    MergeArgs, SyncedPreferencesField,
};
use host::synced::{Field, SyncedFieldUserSettings, SyncedPreferenceMergers, SyncedPreferences};
use std::collections::BTreeMap;
use std::rc::Rc;

const DIRTY_FIELDS_KEY: &str = "UserSettings:syncedPreferencesDirtyFields";
const LOCAL_KEY: &str = "UserSettings:syncedPreferencesLocal";
const WIRE_KEY: &str = "UserSettings:syncedPreferencesWire";
const RECENT_ACK_KEY: &str = "UserSettings:syncedPreferencesRecentAck";
const RECENT_ACK_WINDOW_MS: f64 = 60_000.0;
const MAX_CONFLICT_RETRIES: u32 = 3;

enum FlushTimer {
    Microtask,
    #[allow(dead_code)]
    Later(later::Held),
}

/// Nothing follows this; [`UserSettingsStore::synced_preferences`] is what stores look at.
#[derive(Default)]
pub struct Sync {
    /// What the server has, as far as is known.
    wire: Rc<SyncedPreferences>,
    /// The same as it wrote it; the next change says that it is based on this.
    wire_base: Option<Str>,
    timer: Option<FlushTimer>,
    in_flight: bool,
    waiting: Vec<Pushed>,
    consecutive_429s: u32,
    conflict_retries: u32,
    /// In the order in which they were changed.
    dirty: Vec<SyncedPreferencesField>,
    in_flight_fields: Vec<SyncedPreferencesField>,
    in_flight_preferences: Option<Rc<SyncedPreferences>>,
    /// Until when.
    recently_acked: BTreeMap<SyncedPreferencesField, f64>,
    generation: u32,
    observed_local_raw: Option<Str>,
    mergers: BTreeMap<SyncedPreferencesField, SyncedPreferenceMergers>,
}

/// A request on its way.
struct Flight {
    waiting: Vec<Pushed>,
    fields: Vec<SyncedPreferencesField>,
    snapshot: Rc<SyncedPreferences>,
    encoded: Str,
    base_hash: Option<String>,
    epoch: u32,
    generation: u32,
}

fn complete(waiting: Vec<Pushed>, result: &Result<(), Error>) {
    waiting.into_iter().for_each(|done| done(result.clone()));
}

pub fn write(key: &str, value: Option<String>) {
    // The tests of this crate have no storage.
    if cfg!(target_arch = "wasm32") {
        match value {
            Some(value) => app().set(key, value),
            None => app().remove(key),
        }
    }
}

fn write_preferences(key: &str, preferences: &SyncedPreferences) -> Option<Str> {
    let encoded = encode_synced_preferences(preferences);
    let raw: Str = encoded.clone().into();
    write(key, (!encoded.is_empty()).then_some(encoded));
    Some(raw)
}

fn read_raw(key: &str) -> Str {
    app().get(key).unwrap_or_default()
}

fn read_dirty() -> Vec<SyncedPreferencesField> {
    let mut fields = Vec::new();
    for name in app().get_json::<Vec<serde_json::Value>>(DIRTY_FIELDS_KEY).unwrap_or_default() {
        if let Some(field) = name.as_str().and_then(synced_preferences_field).filter(|field| !fields.contains(field)) {
            fields.push(field);
        }
    }
    fields
}

fn read_recent_ack() -> BTreeMap<SyncedPreferencesField, f64> {
    let now = base::time::now();
    let raw = app().get_json::<BTreeMap<String, serde_json::Value>>(RECENT_ACK_KEY).unwrap_or_default();
    let known = |(name, until): (String, serde_json::Value)| Some((synced_preferences_field(&name)?, until.as_f64()?));
    raw.into_iter().filter_map(known).filter(|(_, until)| *until > now).collect()
}

/// Of `MessageGroupSpacing.ts`.
fn migrate_legacy_message_group_spacing(legacy: f64, compact: bool) -> (f64, f64) {
    const COMFY: f64 = 16.0;
    const COMPACT: f64 = 0.0;
    if legacy == if compact { COMPACT } else { COMFY } {
        (COMFY, COMPACT)
    } else {
        (legacy, legacy)
    }
}

fn normalize_legacy_message_group_spacing_preference(preferences: &mut SyncedPreferences, compact: bool) -> bool {
    let Some(accessibility) = &mut preferences.accessibility else { return false };
    let (Some(legacy), None) = (accessibility.message_group_spacing, accessibility.compact_message_group_spacing) else { return false };
    let (comfy, dense) = migrate_legacy_message_group_spacing(legacy, compact);
    let accessibility = Rc::make_mut(accessibility);
    accessibility.message_group_spacing = Some(comfy);
    accessibility.compact_message_group_spacing = Some(dense);
    true
}

impl Sync {
    fn mark_dirty(&mut self, field: SyncedPreferencesField) {
        if !self.dirty.contains(&field) {
            self.dirty.push(field);
        }
        self.write_dirty();
    }
    fn write_dirty(&self) {
        let mut names = self.dirty.clone();
        names.sort_unstable();
        write(DIRTY_FIELDS_KEY, if names.is_empty() { None } else { serde_json::to_string(&names).ok() });
    }
    fn write_recent_ack(&self) {
        let until: BTreeMap<_, _> = self.recently_acked.iter().map(|(field, until)| (*field, *until as u64)).collect();
        write(RECENT_ACK_KEY, if until.is_empty() { None } else { serde_json::to_string(&until).ok() });
    }
    fn mark_acked(&mut self, fields: &[SyncedPreferencesField]) {
        let until = base::time::now() + RECENT_ACK_WINDOW_MS;
        let mut changed = false;
        for field in fields.iter().filter(|field| !self.dirty.contains(field)) {
            self.recently_acked.insert(field, until);
            changed = true;
        }
        if changed {
            self.write_recent_ack();
        }
    }
    fn still_acked(&mut self) -> Vec<SyncedPreferencesField> {
        let (now, before) = (base::time::now(), self.recently_acked.len());
        self.recently_acked.retain(|_, until| *until > now);
        if self.recently_acked.len() != before {
            self.write_recent_ack();
        }
        self.recently_acked.keys().copied().collect()
    }
    fn landed(&mut self) {
        self.in_flight = false;
        self.in_flight_fields.clear();
        self.in_flight_preferences = None;
    }
    fn wait_again(&mut self, mut waiting: Vec<Pushed>) {
        waiting.append(&mut self.waiting);
        self.waiting = waiting;
    }
    fn backoff_ms(&self) -> f64 {
        (1000.0 * 2f64.powi(self.consecutive_429s.min(6) as i32)).min(60_000.0)
    }
    fn retry_delay_ms(&self, error: &Error) -> f64 {
        let advertised = error.retry_after.filter(|seconds| seconds.is_finite() && *seconds > 0.0).map_or(0.0, |seconds| (seconds * 1000.0).ceil());
        advertised.max(self.backoff_ms()).min(60_000.0)
    }
}

impl UserSettingsStore {
    /// What this computer kept, and what other windows of it change.
    pub(super) fn begin_sync(&'static self) {
        let raw = read_raw(LOCAL_KEY);
        self.synced_preferences.set_always(Rc::new(decode_synced_preferences_lenient(Some(&raw))));
        {
            let mut sync = self.sync.borrow_mut();
            sync.wire = Rc::new(decode_synced_preferences_lenient(Some(&read_raw(WIRE_KEY))));
            sync.dirty = read_dirty();
            sync.recently_acked = read_recent_ack();
        }
        app()
            .on_change(move |change| {
                if !change.external || change.key.as_deref().is_some_and(|key| key != LOCAL_KEY) {
                    return;
                }
                if change.key.is_none() {
                    let dirty = read_dirty();
                    self.sync.borrow_mut().dirty = dirty;
                }
                let raw = read_raw(LOCAL_KEY);
                if self.sync.borrow().observed_local_raw.as_ref() == Some(&raw) {
                    return;
                }
                self.sync.borrow_mut().observed_local_raw = Some(raw.clone());
                rx::batch(|| self.merge_incoming_synced_preferences(decode_synced_preferences_lenient(Some(&raw))));
            })
            .forever();
    }

    pub(super) fn forget_synced_preferences(&self) {
        self.synced_preferences.set_always(Rc::default());
        let waiting = {
            let mut sync = self.sync.borrow_mut();
            let mergers = std::mem::take(&mut sync.mergers);
            let generation = sync.generation + 1;
            let old = std::mem::replace(&mut *sync, Sync { mergers, generation, ..Default::default() });
            sync.write_dirty();
            sync.write_recent_ack();
            old.waiting
        };
        write(LOCAL_KEY, None);
        write(WIRE_KEY, None);
        complete(waiting, &Ok(()));
    }

    pub fn get_sub_preference<M>(&self, field: Field<M>) -> Option<Rc<M>> {
        self.synced_preferences.with(|all| (field.get)(all))
    }
    pub fn set_sub_preference<M: Clone>(&self, field: Field<M>, value: Rc<M>) {
        self.change_synced_preference(field.name, &|all| (field.set)(all, value.clone()), Box::new(|_| {}));
    }
    pub fn get_sanitize_urls(&self) -> bool {
        self.synced_preferences.with(|all| all.sanitize_urls)
    }
    pub fn set_sanitize_urls(&self, value: bool) {
        self.change_field("sanitizeUrls", &|all| all.sanitize_urls = value, Box::new(|_| {}));
    }

    fn change_field(&self, field: SyncedPreferencesField, set: &dyn Fn(&mut SyncedPreferences), done: Pushed) {
        let mut all = (*self.synced_preferences.get_untracked()).clone();
        set(&mut all);
        self.sync.borrow_mut().mark_dirty(field);
        self.put_synced_preferences(all);
        self.sync.borrow_mut().waiting.push(done);
        self.schedule_flush();
    }

    /// Keeps them on this computer too. Those who follow are told last, when nothing is borrowed.
    fn put_synced_preferences(&self, all: SyncedPreferences) {
        let raw = write_preferences(LOCAL_KEY, &all);
        self.sync.borrow_mut().observed_local_raw = raw;
        self.synced_preferences.set_always(Rc::new(all));
    }

    pub(super) fn take_synced_preferences(&self, raw: &Str) {
        self.sync.borrow_mut().wire_base = Some(raw.clone());
        self.merge_incoming_synced_preferences(decode_synced_preferences_lenient(Some(raw)));
    }

    fn merge_incoming_synced_preferences(&self, mut incoming: SyncedPreferences) {
        let migrated = normalize_legacy_message_group_spacing_preference(&mut incoming, self.message_display_compact.get_untracked());
        let local = self.synced_preferences.get_untracked();
        let (protected, acked, in_flight_preferences, in_flight, mergers) = {
            let mut sync = self.sync.borrow_mut();
            let protected: Vec<_> = sync.dirty.iter().chain(&sync.in_flight_fields).copied().collect();
            (protected, sync.still_acked(), sync.in_flight_preferences.clone(), sync.in_flight, sync.mergers.clone())
        };
        let migrated_unsaved = migrated && !protected.contains(&"accessibility");
        let settled = |field: SyncedPreferencesField, local: &SyncedPreferences, incoming: &SyncedPreferences| {
            let merge = mergers.get(field)?.merge_settled.clone()?;
            let mut into = incoming.clone();
            merge(local, incoming, &mut into).then_some(into)
        };
        let done = merge_incoming_synced_preferences(MergeArgs {
            local: &local,
            incoming: &incoming,
            protected_fields: &protected,
            recently_acked_fields: &acked,
            in_flight: in_flight_preferences.as_deref(),
            sync_in_flight: in_flight,
            merge_settled: Some(&settled),
        });
        let mut merged = done.merged.clone();
        for (field, mergers) in &mergers {
            if let Some(rebase) = mergers.rebase_unsaved.as_ref().filter(|_| protected.contains(field)) {
                rebase(&done.merged, &incoming, &mut merged);
            }
        }
        done.dirty_fields.iter().for_each(|field| self.sync.borrow_mut().mark_dirty(field));
        if !done.dirty_fields.is_empty() && !in_flight {
            self.schedule_flush();
        }
        let wire_changed = !synced_preferences_equal(&done.wire, &self.sync.borrow().wire);
        let local_changed = !synced_preferences_equal(&merged, &local);
        if migrated_unsaved {
            self.sync.borrow_mut().mark_dirty("accessibility");
        }
        if !wire_changed && !local_changed {
            return;
        }
        write_preferences(WIRE_KEY, &done.wire);
        self.sync.borrow_mut().wire = Rc::new(done.wire);
        if local_changed {
            self.put_synced_preferences(merged);
        }
    }

    fn unsaved(&self) -> Vec<SyncedPreferencesField> {
        let wire = self.sync.borrow().wire.clone();
        changed_synced_preference_fields(&self.synced_preferences.get_untracked(), &wire)
    }

    pub(super) fn flush_what_is_dirty(&self) {
        if !self.sync.borrow().dirty.is_empty() {
            self.schedule_flush();
        }
    }

    pub fn resume_synced_preferences_flush(&self) {
        if !self.sync.borrow().waiting.is_empty() || !self.sync.borrow().dirty.is_empty() || !self.unsaved().is_empty() {
            self.schedule_flush();
        }
    }

    fn schedule_flush(&self) {
        let hydrated = self.hydrated.get_untracked();
        let mut sync = self.sync.borrow_mut();
        if sync.timer.is_some() || sync.in_flight || !hydrated {
            return;
        }
        sync.timer = Some(FlushTimer::Microtask);
        later::soon(|| {
            let store = user_settings();
            {
                let mut sync = store.sync.borrow_mut();
                if !matches!(sync.timer, Some(FlushTimer::Microtask)) {
                    return;
                }
                sync.timer = None;
            }
            store.run_flush();
        });
    }

    fn run_flush(&'static self) {
        if let Some(flight) = self.begin_flush() {
            later::send(self, flight);
        }
    }

    fn begin_flush(&self) -> Option<Flight> {
        if self.sync.borrow().in_flight {
            return None;
        }
        let waiting = std::mem::take(&mut self.sync.borrow_mut().waiting);
        let changed = self.unsaved();
        if changed.is_empty() {
            {
                let mut sync = self.sync.borrow_mut();
                if !std::mem::take(&mut sync.dirty).is_empty() {
                    sync.write_dirty();
                }
            }
            complete(waiting, &Ok(()));
            return None;
        }
        let snapshot = self.synced_preferences.get_untracked();
        let mut sync = self.sync.borrow_mut();
        let dirty: Vec<_> = sync.dirty.iter().copied().filter(|field| changed.contains(field)).collect();
        let fields = if dirty.is_empty() { changed } else { dirty };
        sync.in_flight = true;
        sync.generation += 1;
        sync.in_flight_fields = fields.clone();
        sync.in_flight_preferences = Some(snapshot.clone());
        Some(Flight {
            waiting,
            fields,
            encoded: encode_synced_preferences(&snapshot).into(),
            snapshot,
            base_hash: sync.wire_base.as_deref().and_then(synced_preferences_base_hash),
            epoch: self.account_epoch.get_untracked(),
            generation: sync.generation,
        })
    }

    fn is_stale(&self, flight: &Flight) -> bool {
        self.account_epoch.get_untracked() != flight.epoch || self.sync.borrow().generation != flight.generation
    }

    /// Answers the flight when the server has something newer, which has to be fetched first.
    fn finish_flush(&'static self, mut flight: Flight, answer: Result<wire::UserSettings, Error>) -> Option<Flight> {
        let waiting = |flight: &mut Flight| std::mem::take(&mut flight.waiting);
        if self.is_stale(&flight) {
            complete(flight.waiting, &Ok(()));
            return None;
        }
        let error = match answer {
            Ok(settings) => {
                rx::batch(|| self.saved(&flight, &settings));
                {
                    let mut sync = self.sync.borrow_mut();
                    sync.consecutive_429s = 0;
                    sync.conflict_retries = 0;
                }
                complete(waiting(&mut flight), &Ok(()));
                if !self.sync.borrow().dirty.is_empty() || !self.unsaved().is_empty() {
                    self.schedule_flush();
                }
                return None;
            }
            Err(error) => error,
        };
        let mut sync = self.sync.borrow_mut();
        let conflict = error.status == 409 && error.has_code(api_error_codes::SYNCED_PREFERENCES_CONFLICT);
        if conflict && sync.conflict_retries < MAX_CONFLICT_RETRIES {
            sync.conflict_retries += 1;
            return Some(flight);
        }
        sync.landed();
        if error.status == 429 {
            sync.consecutive_429s += 1;
            let ms = sync.retry_delay_ms(&error);
            LOGGER.warn(format!("synced_preferences PATCH rate-limited; retry in {}s (attempt {})", (ms / 1000.0).round(), sync.consecutive_429s));
            sync.wait_again(waiting(&mut flight));
            sync.timer = Some(FlushTimer::Later(later::after(ms as i32, || {
                user_settings().sync.borrow_mut().timer = None;
                user_settings().run_flush();
            })));
            return None;
        }
        if error.is_aborted() {
            sync.wait_again(waiting(&mut flight));
            drop(sync);
            self.schedule_flush();
            return None;
        }
        sync.conflict_retries = 0;
        drop(sync);
        LOGGER.error(format!("Failed to save synced preferences: {error:?}"));
        complete(flight.waiting, &Err(error));
        None
    }

    fn saved(&self, flight: &Flight, settings: &wire::UserSettings) {
        let still_changed = changed_synced_preference_fields(&flight.snapshot, &self.synced_preferences.get_untracked());
        let acked: Vec<_> = flight.fields.iter().copied().filter(|field| !still_changed.contains(field)).collect();
        {
            let mut sync = self.sync.borrow_mut();
            sync.landed();
            sync.dirty.retain(|field| !acked.contains(field));
            sync.write_dirty();
        }
        match &settings.synced_preferences {
            WireField::Absent => {
                self.sync.borrow_mut().wire_base = Some(flight.encoded.clone());
                self.merge_incoming_synced_preferences((*flight.snapshot).clone());
            }
            confirmed => self.take_synced_preferences(&confirmed.or(Str::default())),
        }
        self.sync.borrow_mut().mark_acked(&acked);
    }

    /// What the server has after a conflict; ours is sent again on top of it.
    fn finish_refetch(&'static self, flight: Flight, answer: Result<wire::UserSettings, Error>) {
        if self.is_stale(&flight) {
            complete(flight.waiting, &Ok(()));
            return;
        }
        self.sync.borrow_mut().landed();
        match answer {
            Err(error) => {
                self.sync.borrow_mut().conflict_retries = 0;
                LOGGER.error(format!("Failed to refetch synced preferences after a conflict: {error:?}"));
                complete(flight.waiting, &Err(error));
            }
            Ok(settings) => {
                if settings.synced_preferences.is_present() {
                    rx::batch(|| self.take_synced_preferences(&settings.synced_preferences.or(Str::default())));
                }
                self.sync.borrow_mut().wait_again(flight.waiting);
                self.schedule_flush();
            }
        }
    }
}

impl SyncedFieldUserSettings for UserSettingsStore {
    fn is_hydrated(&self) -> bool {
        self.hydrated.get()
    }
    fn get_account_epoch(&self) -> u32 {
        self.account_epoch.get()
    }
    fn get_synced_preferences(&self) -> Rc<SyncedPreferences> {
        self.synced_preferences.get()
    }
    fn change_synced_preference(&self, field: SyncedPreferencesField, set: &dyn Fn(&mut SyncedPreferences), done: Pushed) {
        if self.awaiting_account_settings.get_untracked() {
            done(Ok(()));
            return;
        }
        rx::batch(|| self.change_field(field, set, done));
    }
    fn set_sub_preference_mergers(&self, field: SyncedPreferencesField, mergers: SyncedPreferenceMergers) {
        self.sync.borrow_mut().mergers.insert(field, mergers);
    }
}

/// Microtasks, timers and requests of the browser.
#[cfg(target_arch = "wasm32")]
mod later {
    use super::*;
    pub type Held = host::timers::Timer;

    pub fn soon(run: impl FnOnce() + 'static) {
        view::spawn(async move { run() });
    }
    pub fn after(ms: i32, run: impl FnOnce() + 'static) -> Held {
        Held::after(ms, run)
    }
    pub fn send(store: &'static UserSettingsStore, flight: Flight) {
        let preferences = (!flight.encoded.is_empty()).then(|| flight.encoded.clone());
        let mut body = serde_json::json!({ "synced_preferences": preferences });
        if let Some(hash) = &flight.base_hash {
            body["synced_preferences_base_hash"] = hash.as_str().into();
        }
        view::spawn(async move {
            let answer = http::patch(USER_SETTINGS).json(&body).send::<wire::UserSettings>().await;
            if let Some(flight) = store.finish_flush(flight, answer) {
                let answer = http::get(USER_SETTINGS).send::<wire::UserSettings>().await;
                store.finish_refetch(flight, answer);
            }
        });
    }
}
/// The tests look at what would have happened.
#[cfg(not(target_arch = "wasm32"))]
mod later {
    use super::*;
    use std::cell::RefCell;
    pub type Held = ();
    #[derive(Default)]
    pub struct Outside {
        pub soon: RefCell<Vec<Box<dyn FnOnce()>>>,
        pub after: RefCell<Vec<(i32, Box<dyn FnOnce()>)>>,
        pub sent: RefCell<Vec<Flight>>,
    }
    rx::store!(pub fn outside() -> Outside = Outside::default(););

    pub fn soon(run: impl FnOnce() + 'static) {
        outside().soon.borrow_mut().push(Box::new(run));
    }
    pub fn after(ms: i32, run: impl FnOnce() + 'static) -> Held {
        outside().after.borrow_mut().push((ms, Box::new(run)));
    }
    pub fn send(_: &'static UserSettingsStore, flight: Flight) {
        let _ = (http::get(USER_SETTINGS), &flight.base_hash);
        outside().sent.borrow_mut().push(flight);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use host::synced::field;
    use host::synced::preferences::{ChatInputSettings, PrivacyPreferences};
    use later::outside;
    use std::cell::Cell;

    fn hidden(on: bool) -> Rc<PrivacyPreferences> {
        Rc::new(PrivacyPreferences { disable_stream_previews: on, ..Default::default() })
    }
    fn chat() -> Rc<ChatInputSettings> {
        Rc::new(ChatInputSettings { convert_emoticons: Some(true), ..Default::default() })
    }
    fn answer(preferences: &SyncedPreferences) -> wire::UserSettings {
        wire::UserSettings { synced_preferences: WireField::Is(encode_synced_preferences(preferences).into()), ..Default::default() }
    }
    fn signed_in(preferences: &SyncedPreferences) -> &'static UserSettingsStore {
        user_settings().update_user_settings(&answer(preferences), true);
        user_settings()
    }
    fn microtasks() {
        let soon = outside().soon.take();
        soon.into_iter().for_each(|run| run());
    }
    fn sent() -> Flight {
        microtasks();
        outside().sent.borrow_mut().pop().expect("a request")
    }

    #[test]
    fn changes_of_one_moment_go_out_together_and_later_ones_after_it() {
        let settings = signed_in(&SyncedPreferences::default());
        let pushed = Rc::new(Cell::new(0));
        let count = pushed.clone();
        settings.change_synced_preference("privacy", &|all| all.privacy = Some(hidden(true)), Box::new(move |_| count.set(1)));
        settings.set_sanitize_urls(true);
        let flight = sent();
        assert_eq!(flight.fields, ["privacy", "sanitizeUrls"]);
        assert_eq!(flight.base_hash.as_deref(), Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));

        settings.set_sub_preference(field::PRIVACY, hidden(false));
        microtasks();
        assert!(outside().sent.borrow().is_empty());
        let saved = answer(&flight.snapshot);
        assert!(settings.finish_flush(flight, Ok(saved)).is_none());
        assert_eq!(pushed.get(), 1);
        let second = sent();
        assert_eq!(second.fields, ["privacy"]);
        assert!(!second.snapshot.privacy.as_ref().unwrap().disable_stream_previews);
        let saved = answer(&second.snapshot);
        settings.finish_flush(second, Ok(saved));
        assert!(settings.unsaved().is_empty() && settings.sync.borrow().dirty.is_empty());

        // An older one that arrives now does not undo it.
        settings.update_user_settings(&answer(&SyncedPreferences { privacy: Some(hidden(true)), ..Default::default() }), true);
        assert_eq!(settings.get_sub_preference(field::PRIVACY), Some(hidden(false)));
    }

    #[test]
    fn a_conflict_takes_the_other_change_and_sends_ours_again() {
        let settings = signed_in(&SyncedPreferences::default());
        settings.set_sub_preference(field::PRIVACY, hidden(true));
        let conflict = || {
            let mut failure = http::Failure { status: 409, ..Default::default() };
            failure.code = Some("SYNCED_PREFERENCES_CONFLICT".into());
            http::Error::from(failure)
        };
        let flight = settings.finish_flush(sent(), Err(conflict())).expect("fetch again");
        settings.finish_refetch(flight, Ok(answer(&SyncedPreferences { chat_input: Some(chat()), ..Default::default() })));
        let again = sent();
        assert_eq!((again.snapshot.chat_input.clone(), again.snapshot.privacy.clone()), (Some(chat()), Some(hidden(true))));
        assert_eq!(again.fields, ["privacy"]);
    }

    #[test]
    fn too_many_requests_wait_longer_each_time() {
        let settings = signed_in(&SyncedPreferences::default());
        settings.set_sub_preference(field::PRIVACY, hidden(true));
        let slow = |retry_after| http::Error::from(http::Failure { status: 429, retry_after, ..Default::default() });
        settings.finish_flush(sent(), Err(slow(None)));
        let (ms, run) = outside().after.borrow_mut().pop().unwrap();
        assert_eq!(ms, 2000);
        run();
        settings.finish_flush(sent(), Err(slow(Some(30.0))));
        assert_eq!(outside().after.borrow_mut().pop().unwrap().0, 30_000);
    }

    #[test]
    fn nothing_is_sent_before_the_server_spoke() {
        let settings = user_settings();
        settings.set_sub_preference(field::PRIVACY, hidden(true));
        microtasks();
        assert!(outside().sent.borrow().is_empty());
        signed_in(&SyncedPreferences { chat_input: Some(chat()), ..Default::default() });
        let flight = sent();
        assert_eq!((flight.fields, flight.snapshot.chat_input.clone()), (vec!["privacy"], Some(chat())));
    }

    #[test]
    fn another_account_starts_with_nothing() {
        let settings = signed_in(&SyncedPreferences { privacy: Some(hidden(true)), ..Default::default() });
        settings.set_sanitize_urls(true);
        let flight = sent();
        settings.handle_account_transition();
        assert!(settings.finish_flush(flight, Ok(answer(&SyncedPreferences::default()))).is_none());
        assert_eq!((settings.get_sub_preference(field::PRIVACY), settings.get_sanitize_urls(), settings.is_hydrated()), (None, false, false));
        settings.set_sub_preference(field::PRIVACY, hidden(true));
        assert_eq!(settings.get_sub_preference(field::PRIVACY), None);
    }

    #[test]
    fn old_group_spacing_is_split() {
        assert_eq!(migrate_legacy_message_group_spacing(16.0, false), (16.0, 0.0));
        assert_eq!(migrate_legacy_message_group_spacing(0.0, true), (16.0, 0.0));
        assert_eq!(migrate_legacy_message_group_spacing(8.0, false), (8.0, 8.0));
    }
}
