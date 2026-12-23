// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/SyncedField.ts

use super::proto::Message;
use super::synced_field_budget::{decide_oversize_push, OversizePushDecision, DEFAULT_SYNCED_FIELD_MAX_ENCODED_BYTES};
use super::synced_field_state_machine::{SyncedFieldCommand, SyncedFieldMachine, SyncedFieldMachineEvent};
use super::{Field, SyncedPreferences};
use crate::http::Error;
use crate::log::Logger;
use crate::timers::Timer;
use rx::{autorun, batch, untracked, Observer};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

static LOGGER: Logger = Logger::new("SyncedField");

/// Lays one field of (local, incoming) together into the third; `false` when one of them does not have it.
pub type SyncedPreferenceMerge = Rc<dyn Fn(&SyncedPreferences, &SyncedPreferences, &mut SyncedPreferences) -> bool>;

#[derive(Clone, Default)]
pub struct SyncedPreferenceMergers {
    pub rebase_unsaved: Option<SyncedPreferenceMerge>,
    pub merge_settled: Option<SyncedPreferenceMerge>,
}

pub type Pushed = Box<dyn FnOnce(Result<(), Error>)>;

/// What a field needs of `UserSettings`, which stands in a crate above this one.
pub trait SyncedFieldUserSettings {
    fn is_hydrated(&self) -> bool;
    fn get_account_epoch(&self) -> u32;
    /// All preferences as they are here now.
    fn get_synced_preferences(&self) -> Rc<SyncedPreferences>;
    /// `set` changes the one field; `done` hears when the server has it.
    fn change_synced_preference(&self, field: &'static str, set: &dyn Fn(&mut SyncedPreferences), done: Pushed);
    fn set_sub_preference_mergers(&self, field: &'static str, mergers: SyncedPreferenceMergers);
}

type Settings = &'static dyn SyncedFieldUserSettings;

#[derive(Default)]
struct Ready {
    settings: Cell<Option<Settings>>,
    waiting: RefCell<Vec<Box<dyn FnOnce(Settings)>>>,
}
rx::store!(fn user_settings_ready() -> Ready = Ready::default(););

/// Fields that were made before begin now.
pub fn set_synced_field_user_settings(settings: Settings) {
    let ready = user_settings_ready();
    if ready.settings.get().is_some() {
        return;
    }
    ready.settings.set(Some(settings));
    let waiting = ready.waiting.take();
    waiting.into_iter().for_each(|begin| begin(settings));
}

type Merge<M> = Rc<dyn Fn(&M, &M) -> M>;

/// What `makeSyncedField` is told, see [`synced_field`]. Nothing happens before `start()`.
#[must_use = "it does nothing without `.start()`"]
pub struct SyncedField<T: 'static, M: 'static> {
    field: Field<M>,
    store: &'static T,
    to_message: Box<dyn Fn(&T) -> M>,
    apply_message: Box<dyn Fn(&T, &M)>,
    debounce_ms: f64,
    max_encoded_bytes: usize,
    enabled: Option<Box<dyn Fn() -> bool>>,
    merge_remote: Option<Merge<M>>,
    rebase_unsaved: Option<Merge<M>>,
    merge_settled: Option<Merge<M>>,
    on_pushed: Option<Rc<dyn Fn(&T, &M)>>,
    on_server_loaded: Option<Box<dyn Fn(&T)>>,
}

/// Keeps `store` and one field of the preferences the same, on this computer and every other of the account.
pub fn synced_field<T: 'static, M: Message>(
    field: Field<M>,
    store: &'static T,
    to_message: impl Fn(&T) -> M + 'static,
    apply_message: impl Fn(&T, &M) + 'static,
) -> SyncedField<T, M> {
    SyncedField {
        field,
        store,
        to_message: Box::new(to_message),
        apply_message: Box::new(apply_message),
        debounce_ms: 0.0,
        max_encoded_bytes: DEFAULT_SYNCED_FIELD_MAX_ENCODED_BYTES,
        enabled: None,
        merge_remote: None,
        rebase_unsaved: None,
        merge_settled: None,
        on_pushed: None,
        on_server_loaded: None,
    }
}

impl<T: 'static, M: Message> SyncedField<T, M> {
    /// Changes of the store are looked at this long after the first of them.
    pub fn debounce_ms(mut self, ms: impl Into<f64>) -> Self {
        self.debounce_ms = ms.into();
        self
    }
    pub fn max_encoded_bytes(mut self, bytes: usize) -> Self {
        self.max_encoded_bytes = bytes;
        self
    }
    /// What it reads is followed.
    pub fn enabled(mut self, enabled: impl Fn() -> bool + 'static) -> Self {
        self.enabled = Some(Box::new(enabled));
        self
    }
    /// `(local, incoming)`: what the store takes when something else arrives for the account it already belongs to.
    pub fn merge_remote(mut self, merge: impl Fn(&M, &M) -> M + 'static) -> Self {
        self.merge_remote = Some(Rc::new(merge));
        self
    }
    /// `(local, incoming)`: something else arrives while the change made here is not saved yet.
    pub fn rebase_unsaved(mut self, merge: impl Fn(&M, &M) -> M + 'static) -> Self {
        self.rebase_unsaved = Some(Rc::new(merge));
        self
    }
    /// `(local, incoming)`: something else arrives just after the change made here was saved.
    pub fn merge_settled(mut self, merge: impl Fn(&M, &M) -> M + 'static) -> Self {
        self.merge_settled = Some(Rc::new(merge));
        self
    }
    /// The server has it. Runs in a batch.
    pub fn on_pushed(mut self, run: impl Fn(&T, &M) + 'static) -> Self {
        self.on_pushed = Some(Rc::new(run));
        self
    }
    /// Once for each account, when the store shows what the server has. Runs in a batch.
    pub fn on_server_loaded(mut self, run: impl Fn(&T) + 'static) -> Self {
        self.on_server_loaded = Some(Box::new(run));
        self
    }

    /// Begins now, or as soon as `UserSettings` announced itself.
    pub fn start(self) {
        let defaults = untracked(|| (self.to_message)(self.store));
        let begin = move |settings| Running::begin(self, defaults, settings);
        let ready = user_settings_ready();
        match ready.settings.get() {
            Some(settings) => begin(settings),
            None => ready.waiting.borrow_mut().push(Box::new(begin)),
        }
    }
}

struct Running<T: 'static, M: 'static> {
    config: SyncedField<T, M>,
    settings: Settings,
    defaults: M,
    machine: RefCell<SyncedFieldMachine<M>>,
    last_prepared_bytes: Cell<Option<usize>>,
    owner_epoch: Cell<Option<u32>>,
    observed_epoch: Cell<u32>,
    server_loaded_epoch: Cell<Option<u32>>,
    last_rebased: Rc<RefCell<Option<Rc<M>>>>,
}

/// What the first reaction looks at; a snapshot is the same only while it is the same object.
struct Seen<M> {
    snapshot: Option<Rc<M>>,
    epoch: u32,
    hydrated: bool,
}
impl<M> PartialEq for Seen<M> {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.snapshot, &other.snapshot) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.epoch == other.epoch && self.hydrated == other.hydrated
    }
}

fn for_all<M: Message>(field: Field<M>, merge: Merge<M>, tell: impl Fn(&Rc<M>) + 'static) -> SyncedPreferenceMerge {
    Rc::new(move |local, incoming, into| {
        let (Some(local), Some(incoming)) = ((field.get)(local), (field.get)(incoming)) else { return false };
        let merged = Rc::new(merge(&local, &incoming));
        tell(&merged);
        (field.set)(into, merged);
        true
    })
}

impl<T: 'static, M: Message> Running<T, M> {
    fn begin(config: SyncedField<T, M>, defaults: M, settings: Settings) {
        let last_rebased = Rc::<RefCell<Option<Rc<M>>>>::default();
        let told = last_rebased.clone();
        settings.set_sub_preference_mergers(
            config.field.name,
            SyncedPreferenceMergers {
                rebase_unsaved: config
                    .rebase_unsaved
                    .clone()
                    .map(|merge| for_all(config.field, merge, move |merged| *told.borrow_mut() = Some(merged.clone()))),
                merge_settled: config.merge_settled.clone().map(|merge| for_all(config.field, merge, |_| {})),
            },
        );
        let this = Rc::new(Self {
            config,
            settings,
            defaults,
            machine: RefCell::default(),
            last_prepared_bytes: Cell::new(None),
            owner_epoch: Cell::new(None),
            observed_epoch: Cell::new(0),
            server_loaded_epoch: Cell::new(None),
            last_rebased,
        });
        this.clone().follow_remote();
        this.follow_local();
    }

    fn is_enabled(&self) -> bool {
        self.config.enabled.as_ref().is_none_or(|enabled| enabled())
    }
    fn is_active(&self) -> bool {
        self.machine.borrow().is_active()
    }
    fn build_message(&self) -> M {
        (self.config.to_message)(self.config.store)
    }
    fn remote(&self) -> Option<Rc<M>> {
        (self.config.field.get)(&self.settings.get_synced_preferences())
    }
    fn transition_only(&self, event: SyncedFieldMachineEvent<M>) {
        self.machine.borrow_mut().transition(event)
    }
    fn say(&self, what: &str) -> String {
        format!("{}: {what}", self.config.field.name)
    }

    fn follow_remote(self: Rc<Self>) {
        let last: RefCell<Option<Seen<M>>> = RefCell::default();
        autorun(move || {
            let seen = Seen {
                snapshot: if self.is_active() && self.is_enabled() { self.remote() } else { None },
                epoch: self.settings.get_account_epoch(),
                hydrated: self.settings.is_hydrated(),
            };
            if last.borrow().as_ref() == Some(&seen) {
                return;
            }
            let (snapshot, epoch, hydrated) = (seen.snapshot.clone(), seen.epoch, seen.hydrated);
            last.replace(Some(seen));
            untracked(|| batch(|| self.remote_seen(snapshot, epoch, hydrated)));
        })
        .forever();
    }

    fn remote_seen(&self, snapshot: Option<Rc<M>>, epoch: u32, hydrated: bool) {
        self.observed_epoch.set(epoch);
        if self.owner_epoch.get().is_none() || !self.is_enabled() {
            self.owner_epoch.set(Some(epoch));
        }
        if snapshot.is_none() && self.owner_epoch.get() != Some(epoch) && self.is_active() {
            // Another account that has nothing here yet.
            batch(|| (self.config.apply_message)(self.config.store, &self.defaults));
            self.owner_epoch.set(Some(epoch));
        }
        self.transition_machine(SyncedFieldMachineEvent::RemoteObserved { enabled: self.is_enabled(), snapshot });
        self.notify_server_loaded(epoch, hydrated);
    }

    fn notify_server_loaded(&self, epoch: u32, hydrated: bool) {
        let Some(run) = &self.config.on_server_loaded else { return };
        if !hydrated || self.server_loaded_epoch.get() == Some(epoch) || self.owner_epoch.get() != Some(epoch) {
            return;
        }
        if !self.is_enabled() || !self.is_active() {
            return;
        }
        self.server_loaded_epoch.set(Some(epoch));
        batch(|| run(self.config.store));
    }

    /// MobX's `reaction` with `delay`: what changed first starts the clock, and the store is read when it has run down.
    fn follow_local(self: Rc<Self>) {
        let ms = self.config.debounce_ms;
        let scheduled = Rc::new(Cell::new(false));
        let timer: RefCell<Option<Timer>> = RefCell::default();
        let observer = Rc::new_cyclic(|observer: &Weak<Observer>| {
            let (this, observer) = (self.clone(), observer.clone());
            Observer::new(move || {
                let Some(observer) = observer.upgrade() else { return };
                if ms <= 0.0 {
                    this.look_at_local(&observer);
                } else if !scheduled.replace(true) {
                    let (this, scheduled) = (this.clone(), scheduled.clone());
                    let later = Timer::after(ms, move || {
                        scheduled.set(false);
                        this.look_at_local(&observer);
                    });
                    timer.replace(Some(later));
                }
            })
        });
        observer.run(|| self.local_candidate());
        std::mem::forget(observer);
    }

    fn local_candidate(&self) -> Option<Rc<M>> {
        (self.is_enabled() && self.is_active()).then(|| Rc::new(self.build_message()))
    }

    fn look_at_local(&self, observer: &Observer) {
        let candidate = observer.run(|| self.local_candidate());
        let see = || self.transition_machine(SyncedFieldMachineEvent::LocalObserved { enabled: self.is_enabled(), candidate });
        untracked(|| batch(see));
    }

    fn transition_machine(&self, event: SyncedFieldMachineEvent<M>) {
        self.transition_only(event);
        for _ in 0..8 {
            let command = self.machine.borrow().command.clone();
            match command {
                None => return,
                Some(SyncedFieldCommand::CompareRemote(snapshot)) => self.compare_remote(&snapshot),
                Some(SyncedFieldCommand::ApplyRemote(snapshot)) => self.apply_remote(&snapshot),
                Some(SyncedFieldCommand::PreparePush(candidate)) => self.prepare_push(&candidate),
                Some(SyncedFieldCommand::PushLocal(candidate)) => self.push(candidate),
            }
        }
        LOGGER.error(self.say("state machine command loop exceeded the safety limit; synced persistence disabled"));
        self.transition_only(SyncedFieldMachineEvent::Failed("machine-loop"));
    }

    fn compare_remote(&self, snapshot: &M) {
        if *snapshot == self.build_message() {
            self.owner_epoch.set(Some(self.observed_epoch.get()));
            self.transition_only(SyncedFieldMachineEvent::RemoteMatched);
        } else {
            self.transition_only(SyncedFieldMachineEvent::RemoteNeedsApply);
        }
    }

    fn apply_remote(&self, snapshot: &M) {
        let epoch = Some(self.observed_epoch.get());
        let own_rebase = self.last_rebased.borrow().as_ref().is_some_and(|rebased| **rebased == *snapshot);
        let merged = match &self.config.merge_remote {
            Some(merge) if self.owner_epoch.get() == epoch && !own_rebase => Some(merge(&self.build_message(), snapshot)),
            _ => None,
        };
        batch(|| (self.config.apply_message)(self.config.store, merged.as_ref().unwrap_or(snapshot)));
        self.owner_epoch.set(epoch);
        self.transition_only(SyncedFieldMachineEvent::ApplyFinished);
    }

    fn prepare_push(&self, candidate: &M) {
        let ours = self.settings.is_hydrated() && self.owner_epoch.get() == Some(self.settings.get_account_epoch());
        if !ours || self.remote().is_some_and(|current| *current == *candidate) {
            self.transition_only(SyncedFieldMachineEvent::LocalAlreadySynced);
            return;
        }
        let (bytes, most) = (candidate.to_binary().len(), self.config.max_encoded_bytes);
        let decision = decide_oversize_push(bytes, most, self.last_prepared_bytes.replace(Some(bytes)));
        if decision == OversizePushDecision::Drop {
            LOGGER.error(self.say(&format!("payload of {bytes} bytes exceeds per-field budget of {most}; push dropped.")));
            self.transition_only(SyncedFieldMachineEvent::LocalAlreadySynced);
            return;
        }
        if decision == OversizePushDecision::PushShrinks {
            LOGGER.warn(self.say(&format!(
                "payload of {bytes} bytes is over the per-field budget of {most} but smaller than the previous candidate. Pushing so removals persist."
            )));
        }
        self.transition_only(SyncedFieldMachineEvent::LocalReadyToPush);
    }

    fn push(&self, candidate: Rc<M>) {
        let mut value = candidate.clone();
        if let Some(current) = self.remote().filter(|current| !current.unknown().is_empty()) {
            *Rc::make_mut(&mut value).unknown_mut() = current.unknown().clone();
        }
        let (field, store, on_pushed) = (self.config.field, self.config.store, self.config.on_pushed.clone());
        let done = move |result: Result<(), Error>| match result {
            Ok(()) => {
                if let Some(run) = on_pushed {
                    batch(|| run(store, &candidate));
                }
            }
            Err(error) if error.status == 429 => {}
            Err(error) => LOGGER.warn(format!("{}: failed to sync to server: {error:?}", field.name)),
        };
        self.settings.change_synced_preference(field.name, &|all| (field.set)(all, value.clone()), Box::new(done));
        self.transition_only(SyncedFieldMachineEvent::CommandHandled);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{field, preferences::PrivacyPreferences};
    use super::*;
    use rx::Obs;

    /// A server that takes everything, but only says so when asked to.
    struct Fake {
        all: Obs<Rc<SyncedPreferences>>,
        epoch: Obs<u32>,
        hydrated: Obs<bool>,
        pushes: Cell<u32>,
        waiting: RefCell<Vec<Pushed>>,
    }
    impl SyncedFieldUserSettings for Fake {
        fn is_hydrated(&self) -> bool {
            self.hydrated.get()
        }
        fn get_account_epoch(&self) -> u32 {
            self.epoch.get()
        }
        fn get_synced_preferences(&self) -> Rc<SyncedPreferences> {
            self.all.get()
        }
        fn change_synced_preference(&self, _: &'static str, set: &dyn Fn(&mut SyncedPreferences), done: Pushed) {
            let mut all = (*self.all.get()).clone();
            set(&mut all);
            self.pushes.set(self.pushes.get() + 1);
            self.waiting.borrow_mut().push(done);
            self.all.set_always(Rc::new(all));
        }
        fn set_sub_preference_mergers(&self, _: &'static str, _: SyncedPreferenceMergers) {}
    }

    #[derive(Default)]
    struct Store {
        hide: Obs<bool>,
        loaded: Cell<u32>,
        pushed: Cell<u32>,
    }

    fn remote(hide: bool) -> Rc<SyncedPreferences> {
        let privacy = PrivacyPreferences { disable_stream_previews: hide, ..Default::default() };
        Rc::new(SyncedPreferences { privacy: Some(Rc::new(privacy)), ..Default::default() })
    }

    #[test]
    fn follows_both_ways() {
        let server: &'static Fake = Box::leak(Box::new(Fake {
            all: Obs::new(Rc::default()),
            epoch: Obs::new(0),
            hydrated: Obs::new(false),
            pushes: Cell::new(0),
            waiting: RefCell::default(),
        }));
        let store: &'static Store = Box::leak(Box::default());
        synced_field(
            field::PRIVACY,
            store,
            |store| PrivacyPreferences { disable_stream_previews: store.hide.get(), ..Default::default() },
            |store, message| store.hide.set(message.disable_stream_previews),
        )
        .on_server_loaded(|store| store.loaded.set(store.loaded.get() + 1))
        .on_pushed(|store, _| store.pushed.set(store.pushed.get() + 1))
        .start();
        set_synced_field_user_settings(server);

        // Nothing is sent before the server has spoken.
        store.hide.set(true);
        assert_eq!((server.pushes.get(), store.loaded.get()), (0, 0));
        batch(|| {
            server.hydrated.set(true);
            server.all.set(remote(false));
        });
        assert_eq!((store.hide.get(), store.loaded.get(), server.pushes.get()), (false, 1, 0));

        // A change here goes out once and does not come back.
        store.hide.set(true);
        assert_eq!((server.pushes.get(), store.hide.get()), (1, true));
        assert!(server.all.get().privacy.as_ref().unwrap().disable_stream_previews);
        let done = server.waiting.borrow_mut().pop().unwrap();
        done(Ok(()));
        assert_eq!(store.pushed.get(), 1);

        // Another account without anything: the defaults, and they are not sent.
        batch(|| {
            server.epoch.set(1);
            server.hydrated.set(false);
            server.all.set(Rc::default());
        });
        assert_eq!((store.hide.get(), server.pushes.get()), (false, 1));
    }
}
