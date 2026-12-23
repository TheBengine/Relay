// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/UserProfile.ts

use crate::user::profile::Profile;
use crate::users;
use base::Id;
use host::log::Logger;
use host::timers::Timer;
use rx::ObsMap;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("UserProfile");
const PROFILE_TIMEOUT_MS: i32 = 60_000;

/// A person and a community, or `Id::ME` for the profile outside communities.
type Key = (Id, Id);

#[derive(Default)]
struct Lease {
    count: Cell<u32>,
    expired: Cell<bool>,
}

/// Profiles that were looked at within the last minute, or are on screen.
#[derive(Default)]
pub struct UserProfileStore {
    profiles: ObsMap<Key, Rc<Profile>>,
    profile_timeouts: RefCell<HashMap<Key, Timer>>,
    retained: RefCell<HashMap<Key, Rc<Lease>>>,
}

/// Keeps a profile while it is shown; dropping it lets go.
#[must_use = "dropping it lets the profile go"]
pub struct RetainedProfile {
    key: Key,
    lease: Rc<Lease>,
}

impl Drop for RetainedProfile {
    fn drop(&mut self) {
        let store = user_profile();
        if !store.lease(&self.key).is_some_and(|lease| Rc::ptr_eq(&lease, &self.lease)) {
            return;
        }
        self.lease.count.set(self.lease.count.get().saturating_sub(1));
        if self.lease.count.get() > 0 {
            return;
        }
        store.retained.borrow_mut().remove(&self.key);
        if self.lease.expired.get() {
            store.profiles.remove(&self.key);
        }
    }
}

impl UserProfileStore {
    fn lease(&self, key: &Key) -> Option<Rc<Lease>> {
        self.retained.borrow().get(key).cloned()
    }

    pub fn retain_profile(&self, user_id: Id, guild_id: Option<Id>) -> RetainedProfile {
        let key = (user_id, guild_id.unwrap_or(Id::ME));
        let lease = self.retained.borrow_mut().entry(key).or_default().clone();
        lease.count.set(lease.count.get() + 1);
        RetainedProfile { key, lease }
    }

    pub fn get_profile(&self, user_id: Id, guild_id: Option<Id>) -> Option<Rc<Profile>> {
        self.profiles.get(&(user_id, guild_id.unwrap_or(Id::ME)))
    }

    pub fn handle_gateway_ready(&self) {
        self.clear_all_profiles();
    }

    pub fn handle_profile_invalidate(&self, user_id: Id, guild_id: Option<Id>) {
        let key = (user_id, guild_id.unwrap_or(Id::ME));
        self.clear_profile_timeout(&key);
        self.profiles.remove(&key);
    }

    pub fn handle_guild_member_add(&self, user_id: Id) {
        self.clear_user_profiles(user_id);
    }

    pub fn handle_guild_member_remove(&self, user_id: Id) {
        self.clear_user_profiles(user_id);
    }

    pub fn handle_guild_create(&self) {
        self.clear_all_profiles();
    }

    pub fn handle_guild_delete(&self, unavailable: bool) {
        if !unavailable {
            self.clear_all_profiles();
        }
    }

    pub fn handle_profile_create(&self, profile: Rc<Profile>) {
        if profile.user_id == Id(0) {
            LOGGER.warn("Attempted to set invalid profile");
            return;
        }
        let key = (profile.user_id, profile.guild_id.unwrap_or(Id::ME));
        self.profiles.insert(key, profile);
        self.set_profile_timeout(key);
    }

    pub fn handle_profiles_clear(&self) {
        match rx::untracked(|| users().current_user_id()) {
            Some(own) => self.clear_user_profiles(own),
            None => LOGGER.warn("Attempted to clear profiles without valid user ID"),
        }
    }

    pub(crate) fn clear_all_profiles(&self) {
        let timeouts = self.profile_timeouts.take();
        drop(timeouts);
        self.retained.borrow_mut().clear();
        self.profiles.clear();
    }

    fn clear_user_profiles(&self, user_id: Id) {
        rx::batch(|| {
            for key in rx::untracked(|| self.profiles.keys()) {
                if key.0 == user_id {
                    self.clear_profile_timeout(&key);
                    self.profiles.remove(&key);
                }
            }
        });
    }

    fn clear_profile_timeout(&self, key: &Key) {
        let timer = self.profile_timeouts.borrow_mut().remove(key);
        drop(timer);
    }

    fn set_profile_timeout(&self, key: Key) {
        self.clear_profile_timeout(&key);
        if let Some(lease) = self.lease(&key) {
            lease.expired.set(false);
        }
        let timer = Timer::after(PROFILE_TIMEOUT_MS, move || user_profile().expire(&key));
        self.profile_timeouts.borrow_mut().insert(key, timer);
    }

    fn expire(&self, key: &Key) {
        match self.lease(key) {
            Some(lease) => lease.expired.set(true),
            None => drop(self.profiles.remove(key)),
        }
        self.clear_profile_timeout(key);
    }
}

rx::store!(pub fn user_profile() -> UserProfileStore = UserProfileStore::default(););

/// What the source does when its module loads. A change of language, which clears it too, does not happen here.
pub fn start() {}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::{Field, ProfileWire, User};

    #[test]
    fn a_profile_on_screen_outlives_its_time() {
        let store = user_profile();
        let wire = ProfileWire { user: Field::Is(User { id: Id(5), ..Default::default() }), ..Default::default() };
        let key = (Id(5), Id::ME);
        let put = || store.profiles.insert(key, Rc::new(Profile::new(&wire, None)));
        put();
        let (one, two) = (store.retain_profile(Id(5), None), store.retain_profile(Id(5), None));
        store.expire(&key);
        drop(one);
        assert!(store.get_profile(Id(5), None).is_some());
        drop(two);
        assert!(store.get_profile(Id(5), None).is_none());
        put();
        let old = store.retain_profile(Id(5), None);
        store.expire(&key);
        store.handle_guild_create();
        put();
        drop(old);
        assert!(store.get_profile(Id(5), None).is_some(), "a lease from before counts no more");
        store.expire(&key);
        assert!(store.get_profile(Id(5), None).is_none());
    }
}
