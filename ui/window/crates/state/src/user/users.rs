// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/state/Users.ts

use crate::user::user::User;
use base::wire;
use base::{Id, Str};
use host::log::Logger;
use host::session::session;
use rx::{Obs, ObsMap};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Users");

/// Whether none of `CURRENT_USER_PRIVATE_WIRE_KEYS` is there. The keys of premium and gifts, which `wire::User` does not read,
/// never come without the others.
fn is_public_only_current_user_payload(user: &wire::User) -> bool {
    macro_rules! none_present {
        ($($key:ident)*) => { !($(user.$key.is_present())||*) };
    }
    none_present! {
        is_staff email email_bounced account_limited mfa_enabled authenticator_types verified premium_type premium_since premium_until
        hidden_profile_badges password_last_changed_at last_voice_activity_sharing_change_at nsfw_allowed
        pending_bulk_message_deletion mature_content_unlocked terms_agreed_at privacy_agreed_at traits timezone
        timezone_privacy_flags
    }
}

#[derive(Default)]
pub struct UsersStore {
    users: ObsMap<Id, Rc<User>>,
    user_count: Obs<usize>,
    view_account_key: Obs<Option<Str>>,
    hydrated_account_key: Obs<Option<Str>>,
}

impl UsersStore {
    pub fn user_count(&self) -> usize {
        self.user_count.get()
    }

    pub fn view_account_key(&self) -> Option<Str> {
        self.view_account_key.get()
    }

    /// `None` until the live connection has told who this account is.
    pub fn current_user(&self) -> Option<Rc<User>> {
        let key = session().account_key()?;
        let id = session().user_id()?;
        if self.hydrated_account_key.with(|hydrated| hydrated.as_ref() != Some(&key)) {
            return None;
        }
        self.users.get(&id)
    }

    pub fn current_user_id(&self) -> Option<Id> {
        session().user_id()
    }

    pub fn is_current_user_hydrated(&self) -> bool {
        self.current_user().is_some()
    }

    pub fn users_list(&self) -> Vec<Rc<User>> {
        self.users.values()
    }

    pub fn get_user(&self, id: Id) -> Option<Rc<User>> {
        if Some(id) == self.current_user_id() {
            return self.current_user();
        }
        self.users.get(&id)
    }

    pub fn get_current_user(&self) -> Option<Rc<User>> {
        self.current_user()
    }

    pub fn get_user_by_tag(&self, tag: &str) -> Option<Rc<User>> {
        let bare = tag.to_lowercase();
        self.users_list().into_iter().find(|user| {
            user.tag() == tag
                || tag.strip_prefix(user.username.as_str()).and_then(|rest| rest.strip_prefix('#')) == Some(user.discriminator.as_str())
                || (!user.shows_discriminator() && user.username.to_lowercase() == bare)
        })
    }

    pub fn get_users(&self) -> Vec<Rc<User>> {
        self.users_list()
    }

    pub fn handle_gateway_ready(&self, account_key: &str, current_user: &wire::User, keep_restored_users: bool) {
        if !self.is_current_account(account_key, current_user.id) {
            return;
        }
        rx::batch(|| {
            let keep = keep_restored_users && self.hydrated_account_key.with(|hydrated| hydrated.as_deref() == Some(account_key));
            if !keep {
                self.users.clear();
            }
            self.users.insert(current_user.id, Rc::new(User::new(current_user)));
            self.hydrated(account_key);
        });
    }

    pub fn hydrate_from_snapshot(&self, account_key: &str, current_user: &wire::User, users: &[wire::User]) {
        if !self.is_current_account(account_key, current_user.id) {
            return;
        }
        rx::batch(|| {
            let others = users.iter().filter(|user| user.id != current_user.id);
            self.users.replace(std::iter::once(current_user).chain(others).map(|user| (user.id, Rc::new(User::new(user)))));
            self.hydrated(account_key);
        });
    }

    fn hydrated(&self, account_key: &str) {
        let key = Some(Str::from(account_key.to_string()));
        self.user_count.set(rx::untracked(|| self.users.len()));
        self.hydrated_account_key.set(key.clone());
        self.view_account_key.set(key);
    }

    pub fn reset_account_state(&self) {
        rx::batch(|| {
            self.users.clear();
            self.user_count.set(0);
            self.hydrated_account_key.set(None);
        });
    }

    pub fn handle_user_update(&self, user: &wire::User, clear_missing_optional_fields: bool) {
        rx::batch(|| self.store(user, clear_missing_optional_fields));
    }

    /// People that came with something else (messages, members, ...).
    pub fn cache_users<'a>(&self, users: impl IntoIterator<Item = &'a wire::User>) {
        rx::batch(|| users.into_iter().for_each(|user| self.store(user, false)));
    }

    fn store(&self, user: &wire::User, clear_missing: bool) {
        rx::untracked(|| {
            let existing = self.users.get(&user.id);
            if let Some(existing) = existing {
                let own = Some(user.id) == self.current_user_id();
                if own && !clear_missing && is_public_only_current_user_payload(user) {
                    return;
                }
                self.users.insert(user.id, Rc::new(existing.with_updates(user, clear_missing)));
            } else {
                self.user_count.set(self.user_count.get() + 1);
                self.users.insert(user.id, Rc::new(User::new(user)));
            }
        });
    }

    /// Calls now and whenever the number of known people changes.
    pub fn subscribe(&self, callback: impl Fn() + 'static) -> rx::Disposer {
        callback();
        rx::reaction(|| users().user_count(), move |_, _| callback())
    }

    fn is_current_account(&self, account_key: &str, user: Id) -> bool {
        let same = rx::untracked(|| session().account_key().as_deref() == Some(account_key) && session().user_id() == Some(user));
        if !same {
            LOGGER.error(format!("Cannot hydrate user {user} outside its active account {account_key}"));
        }
        same
    }
}

rx::store!(pub fn users() -> UsersStore = UsersStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(text: &str) -> wire::User {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_own_account_ignores_public_payloads() {
        session().pretend(Id(5), "token");
        let key = session().account_key().unwrap();
        users().cache_users([&wire(r#"{"id":"5","username":"early"}"#)]);
        assert!(users().current_user().is_none() && users().get_user(Id(5)).is_none(), "not before the server said who it is");
        users().handle_gateway_ready(&key, &wire(r#"{"id":"5","username":"a","email":"e","bio":"b"}"#), true);
        assert_eq!((users().user_count(), users().current_user().unwrap().username.as_str()), (1, "a"));
        users().cache_users([&wire(r#"{"id":"5","username":"old","bio":"x"}"#), &wire(r#"{"id":"6","username":"c"}"#)]);
        assert_eq!((users().user_count(), users().current_user().unwrap().username.as_str()), (2, "a"));
        users().handle_user_update(&wire(r#"{"id":"5","username":"new","verified":true}"#), false);
        let own = users().current_user().unwrap();
        assert_eq!((own.username.as_str(), own.bio.cloned().as_deref()), ("new", Some("b")));
        users().handle_user_update(&wire(r#"{"id":"5","username":"newer"}"#), true);
        assert!(users().current_user().unwrap().bio.is_absent());
        let before = users().get_user(Id(6)).unwrap();
        users().cache_users([&wire(r#"{"id":"6","username":"c"}"#)]);
        assert!(Rc::ptr_eq(&before, &users().get_user(Id(6)).unwrap()), "the same stays the same");
        users().handle_gateway_ready("other", &wire(r#"{"id":"5"}"#), false);
        assert_eq!(users().user_count(), 2);
        users().handle_gateway_ready(&key, &wire(r#"{"id":"5","username":"a"}"#), false);
        assert_eq!(users().user_count(), 1);
    }
}
