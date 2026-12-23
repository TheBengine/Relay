// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/state/AuthSession.ts and auth_session/*, without the parts for
// several servers and for a desktop shell

//! Who is signed in, and the other accounts of this window.

mod accounts;

pub use accounts::{Account, UserData};

use crate::account_work::{run_suspended, Transition};
use crate::gateway::{connection, on_event, Event, PresenceUpdate};
use crate::http;
use crate::listeners::{Listeners, Subscription};
use crate::log::Logger;
use crate::storage::{keys::{GATEWAY_PREBOOT_SESSION, PREBOOT_NETWORK_HINT, SHELL_HINT}, app, flush_pending, raw};
use crate::timers::now;
use crate::turns::{spawn, Turns, Waiting};
use base::wire::Field;
use base::Id;
use rx::Obs;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use view::Str;

static LOG: Logger = Logger::new("SessionManager");

const ACTIVE_KEY: &str = "fluxer:auth:active-account-key";
const TOKEN: &str = "token";
const USER_ID: &str = "userId";
const VALIDATION_TIMEOUT: u32 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Initializing,
    Authenticated,
    Switching,
    LoggingOut,
}

#[derive(Clone, PartialEq, Debug)]
pub enum SwitchError {
    /// The server does not accept the token any more; the account is marked in the list.
    Expired,
    UnknownAccount,
    /// Nobody could say whether the token is good.
    Unavailable(Str),
    /// It could not be written down.
    Storage(Str),
}

pub struct Session {
    state: Obs<State>,
    token: Obs<Option<Str>>,
    user_id: Obs<Option<Id>>,
    account_key: Obs<Option<Str>>,
    accounts: Obs<Rc<Vec<Account>>>,
    initialized: Obs<bool>,
    waiting: Waiting,
    watching: Cell<bool>,
    turns: Turns,
    capture_presence: RefCell<Option<Box<dyn Fn() -> Option<Value>>>>,
    invalidated: Listeners<()>,
    reset: Listeners<Transition>,
}

rx::store! {
    pub fn session() -> Session = Session {
        state: Obs::new(State::Idle),
        token: Obs::new(None),
        user_id: Obs::new(None),
        account_key: Obs::new(None),
        accounts: Obs::new(Rc::default()),
        initialized: Obs::new(false),
        waiting: Waiting::new(),
        watching: Cell::new(false),
        turns: Turns::new(),
        capture_presence: RefCell::new(None),
        invalidated: Listeners::new(),
        reset: Listeners::new(),
    };
}

impl Session {
    pub fn token(&self) -> Option<Str> {
        self.token.get()
    }
    pub fn user_id(&self) -> Option<Id> {
        self.user_id.get()
    }
    pub fn account_key(&self) -> Option<Str> {
        self.account_key.get()
    }
    pub fn state(&self) -> State {
        self.state.get()
    }
    pub fn is_authenticated(&self) -> bool {
        self.token.with(Option::is_some) && matches!(self.state.get(), State::Authenticated | State::Switching)
    }
    /// [`Session::initialize`] has found out whether somebody is signed in.
    pub fn is_initialized(&self) -> bool {
        self.initialized.get()
    }
    /// The one used last comes first.
    pub fn accounts(&self) -> Rc<Vec<Account>> {
        self.accounts.get()
    }
    pub fn account(&self, key: &str) -> Option<Account> {
        self.accounts.with(|accounts| accounts.iter().find(|account| &*account.key == key).cloned())
    }
    pub fn current_account(&self) -> Option<Account> {
        self.account(&self.account_key()?)
    }

    /// The server no longer accepts the token: the person is signed out, and the sign-in screen should come.
    pub fn on_invalidated(&'static self, run: impl Fn() + 'static) -> Subscription {
        self.invalidated.add(move |()| run())
    }

    /// Another account took over, or nobody did: `ResettableStates.resetAll()`. The new account's settings are
    /// already readable, and its connection starts afterwards.
    pub fn on_reset(&'static self, run: impl Fn(Transition) + 'static) -> Subscription {
        self.reset.add(move |transition| run(*transition))
    }

    /// Asked for the chosen status when an account is left, to have it again when it comes back.
    pub fn install_presence(&self, capture: impl Fn() -> Option<Value> + 'static) {
        self.capture_presence.replace(Some(Box::new(capture)));
    }

    /// Finds out who was signed in and opens their settings. Then [`crate::gateway::Connection::start`].
    /// The server must be known, see [`crate::instance::resolve`].
    pub async fn initialize(&'static self) {
        if self.state.get_untracked() != State::Idle || self.initialized.get_untracked() {
            return self.waiting.until(|| self.initialized.get_untracked()).await;
        }
        self.state.set(State::Initializing);
        self.watch();
        app().start().await;
        let accounts = accounts::list().await;
        let stored = stored_session();
        let active = stored.and_then(|(user_id, token)| {
            let mut account = accounts.iter().find(|account| account.user_id == user_id)?.clone();
            // A token that was changed just before the window closed stands here first.
            if let Some(token) = token.filter(|token| !token.is_empty()) {
                account.token = token;
            }
            (!account.token.is_empty()).then_some(account)
        });
        self.set_accounts(accounts);
        if let Some(account) = active {
            write_mirror(Some(&account));
            if let Err(error) = app().activate_scope(Some(&account.key)).await {
                LOG.error(format_args!("The account's settings could not be opened: {error:?}"));
            }
            if self.account(&account.key).is_some_and(|stored| stored.token != account.token) {
                self.save(&account).await;
            }
            rx::batch(|| self.become_account(&account));
        } else {
            self.state.set(State::Idle);
        }
        self.initialized.set(true);
        self.waiting.look_again();
    }

    fn watch(&'static self) {
        if self.watching.replace(true) {
            return;
        }
        on_event(|event| match event {
            Event::AuthSessionChange(change) => {
                if let Some(token) = change.new_token.value().filter(|token| !token.is_empty()) {
                    session().set_token(token.clone());
                }
            }
            Event::Ready(ready) => session().take_user_data(&ready.user),
            // `syncAccountUserData` in `UserUpdate.ts`
            Event::UserUpdate(user) if session().user_id.get_untracked() == Some(user.id) => session().take_user_data(user),
            _ => {}
        })
        .forever();
    }

    fn take_user_data(&'static self, user: &base::wire::User) {
        self.update_user_data(user.id, |previous| UserData {
            username: text(&user.username, previous.map(|data| &data.username)),
            discriminator: text(&user.discriminator, previous.map(|data| &data.discriminator)),
            global_name: user.global_name.over(previous.and_then(|data| data.global_name.clone())),
            email: user.email.over(previous.and_then(|data| data.email.clone())),
            avatar: user.avatar.value().cloned(),
        });
    }

    fn become_account(&self, account: &Account) {
        self.account_key.set(Some(account.key.clone()));
        self.user_id.set(Some(account.user_id));
        self.token.set(Some(account.token.clone()));
        self.state.set(State::Authenticated);
    }

    fn become_nobody(&self) {
        self.token.set(None);
        self.user_id.set(None);
        self.account_key.set(None);
        self.state.set(State::Idle);
    }

    fn set_accounts(&self, mut accounts: Vec<Account>) {
        accounts.sort_by(|a, b| b.last_active.total_cmp(&a.last_active));
        self.accounts.set(Rc::new(accounts));
    }

    fn edit(&self, key: &str, edit: impl FnOnce(&mut Account)) {
        let mut accounts = self.accounts.get_untracked().to_vec();
        if let Some(account) = accounts.iter_mut().find(|account| &*account.key == key) {
            edit(account);
            self.set_accounts(accounts);
        }
    }

    fn upsert(&self, account: &Account) {
        let mut accounts = self.accounts.get_untracked().to_vec();
        match accounts.iter_mut().find(|known| known.key == account.key) {
            Some(known) => *known = Account { position: account.position.or(known.position), ..account.clone() },
            None => accounts.push(account.clone()),
        }
        self.set_accounts(accounts);
    }

    async fn save(&self, account: &Account) {
        self.upsert(account);
        if let Err(error) = accounts::save(account).await {
            LOG.error(format_args!("The account was not written down: {error}"));
        }
    }

    /// Signs in with what the server answered to a sign-in, and connects.
    pub async fn login(&'static self, token: Str, user_id: Id, user_data: Option<UserData>) -> Result<(), SwitchError> {
        self.initialize().await;
        let _turn = self.turns.take().await;
        let key = accounts::account_key(user_id);
        let existing = self.account(&key);
        let account = Account {
            key: key.clone(),
            user_id,
            token,
            user_data: user_data.or_else(|| existing.as_ref()?.user_data.clone()),
            presence_intent: existing.as_ref().and_then(|account| account.presence_intent.clone()),
            last_active: now(),
            is_valid: true,
            position: existing.and_then(|account| account.position),
        };
        if self.account_key.get_untracked().as_ref() == Some(&key) {
            write_mirror(Some(&account));
            self.save(&account).await;
            rx::batch(|| self.become_account(&account));
            connection().start();
            return Ok(());
        }
        self.enter(account).await
    }

    /// Goes to another account of the list, and connects.
    pub async fn switch_account(&'static self, key: &str) -> Result<(), SwitchError> {
        self.initialize().await;
        let _turn = self.turns.take().await;
        if self.account_key.get_untracked().as_deref() == Some(key) {
            return Ok(());
        }
        let mut account = self.account(key).ok_or(SwitchError::UnknownAccount)?;
        if !account.is_valid || account.token.is_empty() {
            return Err(SwitchError::Expired);
        }
        self.validate(&account).await?;
        account.last_active = now();
        self.state.set(State::Switching);
        let entered = self.enter(account).await;
        if entered.is_err() {
            self.state.set(if self.token.get_untracked().is_some() { State::Authenticated } else { State::Idle });
        }
        entered
    }

    async fn validate(&'static self, account: &Account) -> Result<(), SwitchError> {
        let answer = http::get("/users/@me")
            .without_auth()
            .header("Authorization", &*account.token)
            .timeout(VALIDATION_TIMEOUT)
            .retries(0)
            .send::<Value>()
            .await;
        match answer {
            Ok(user) if user["id"].as_str().and_then(Id::parse) == Some(account.user_id) => Ok(()),
            Err(error) if error.status != 401 => Err(SwitchError::Unavailable(error.to_string().into())),
            _ => {
                self.mark_invalid(&account.key).await;
                Err(SwitchError::Expired)
            }
        }
    }

    async fn enter(&'static self, account: Account) -> Result<(), SwitchError> {
        let left = self.current_account();
        let result = run_suspended(Transition::AccountSwitch, |_| async move {
            flush_pending();
            app().flush().await;
            if let Some(mut left) = left.clone() {
                left.presence_intent = self.captured_presence().or(left.presence_intent);
                left.last_active = now();
                self.save(&left).await;
            }
            write_mirror(Some(&account));
            accounts::save(&account).await.map_err(|error| {
                write_mirror(left.as_ref());
                SwitchError::Storage(error.into())
            })?;
            if let Err(error) = app().activate_scope(Some(&account.key)).await {
                write_mirror(left.as_ref());
                return Err(SwitchError::Storage(format!("{error:?}").into()));
            }
            self.leave_connection();
            rx::batch(|| {
                self.upsert(&account);
                self.become_account(&account);
            });
            self.reset.tell(&Transition::AccountSwitch);
            if let Some(sudo) = http::sudo() {
                sudo.set_token(None);
            }
            Ok(())
        })
        .await;
        match result {
            Some(Ok(())) => {
                connection().start();
                Ok(())
            }
            Some(error) => error,
            None => Err(SwitchError::Unavailable("The account is being changed already".into())),
        }
    }

    fn captured_presence(&self) -> Option<Value> {
        self.capture_presence.borrow().as_ref().and_then(|capture| capture())
    }

    fn leave_connection(&self) {
        let away = PresenceUpdate { status: "invisible".into(), afk: Some(false), mobile: None, custom_status: Some(None) };
        connection().update_presence(away);
        connection().stop();
    }

    /// Signs out: the account and its settings leave this window. `notify` ends the session at the server too.
    pub async fn logout(&'static self, notify: bool) {
        let _turn = self.turns.take().await;
        self.forget_current(notify).await;
    }

    async fn forget_current(&'static self, notify: bool) {
        let account = self.current_account();
        self.state.set(State::LoggingOut);
        let done = run_suspended(Transition::Logout, |suspension| async move {
            write_mirror(None);
            self.leave_connection();
            self.reset.tell(&Transition::Logout);
            if let Some(account) = account.as_ref().filter(|account| notify && !account.token.is_empty()) {
                let told = http::post("/auth/logout")
                    .within(suspension)
                    .without_auth()
                    .header("Authorization", &*account.token)
                    .timeout(VALIDATION_TIMEOUT)
                    .retries(0)
                    .done()
                    .await;
                if let Err(error) = told {
                    LOG.warn(format_args!("Logout request failed: {error}"));
                }
            }
            flush_pending();
            app().flush().await;
            if let Err(error) = app().activate_scope(None).await {
                LOG.error(format_args!("The signed-out settings could not be opened: {error:?}"));
            }
            if let Some(account) = &account {
                self.delete(account).await;
            }
            if let Some(sudo) = http::sudo() {
                sudo.set_token(None);
            }
            rx::batch(|| self.become_nobody());
        });
        if done.await.is_none() {
            LOG.warn("Signing out while the account was being changed");
        }
    }

    async fn delete(&self, account: &Account) {
        if let Err(error) = accounts::delete(account.user_id).await {
            LOG.error(format_args!("The account was not deleted: {error}"));
        }
        if let Err(error) = app().delete_scope(&account.key).await {
            LOG.error(format_args!("The account's settings were not deleted: {error:?}"));
        }
        let left = self.accounts.get_untracked().iter().filter(|known| known.key != account.key).cloned().collect();
        self.set_accounts(left);
    }

    pub async fn remove_account(&'static self, key: &str) {
        let _turn = self.turns.take().await;
        if self.account_key.get_untracked().as_deref() == Some(key) {
            self.forget_current(false).await;
        } else if let Some(account) = self.account(key) {
            self.delete(&account).await;
        }
    }

    /// The server gave the account that is signed in a new token.
    pub fn set_token(&'static self, token: Str) {
        let Some(mut account) = self.current_account() else { return };
        account.token = token.clone();
        account.last_active = now();
        write_mirror(Some(&account));
        connection().set_token(token.clone());
        rx::batch(|| {
            self.token.set(Some(token));
            self.upsert(&account);
        });
        spawn(async move { self.save(&account).await });
    }

    pub fn update_user_data(&'static self, user_id: Id, data: impl FnOnce(Option<&UserData>) -> UserData) {
        let key = accounts::account_key(user_id);
        let Some(account) = self.account(&key) else { return };
        let data = data(account.user_data.as_ref());
        if account.user_data.as_ref() == Some(&data) {
            return;
        }
        let change = json!({"userData": data});
        self.edit(&key, |account| account.user_data = Some(data));
        spawn(accounts::change(user_id, change));
    }

    /// The order in the account list.
    pub fn reorder_accounts(&'static self, keys: &[Str]) {
        let positions: BTreeMap<&Str, u32> = keys.iter().zip(0..).collect();
        let mut accounts = self.accounts.get_untracked().to_vec();
        for account in &mut accounts {
            if let Some(position) = positions.get(&account.key) {
                account.position = Some(*position);
                spawn(accounts::change(account.user_id, json!({"switcherPosition": position})));
            }
        }
        self.set_accounts(accounts);
    }

    async fn mark_invalid(&self, key: &str) {
        self.edit(key, |account| account.is_valid = false);
        if let Some(account) = self.account(key) {
            accounts::change(account.user_id, json!({"isValid": false})).await;
        }
    }

    /// The live connection was refused with this account's token.
    pub(crate) fn token_refused(&'static self) {
        let Some(key) = self.account_key.get_untracked() else { return };
        write_mirror(None);
        rx::batch(|| {
            self.become_nobody();
            self.reset.tell(&Transition::Logout);
        });
        spawn(async move {
            self.mark_invalid(&key).await;
            app().reset_account(&[crate::storage::keys::MESSAGING_DRAFTS]).await;
            if let Err(error) = app().activate_scope(None).await {
                LOG.error(format_args!("The signed-out settings could not be opened: {error:?}"));
            }
            self.invalidated.tell(&());
        });
    }

    /// For tests: somebody is signed in.
    pub fn pretend(&self, user_id: Id, token: &str) {
        let account = Account {
            key: accounts::account_key(user_id),
            user_id,
            token: token.to_string().into(),
            user_data: None,
            presence_intent: None,
            last_active: now(),
            is_valid: true,
            position: None,
        };
        rx::batch(|| {
            self.upsert(&account);
            self.become_account(&account);
            self.initialized.set(true);
        });
    }
}

fn text(new: &Field<Str>, old: Option<&Str>) -> Str {
    new.value().or(old).cloned().unwrap_or_default()
}

/// `token` and `userId` stand in localStorage too, so that a start knows them at once.
fn write_mirror(account: Option<&Account>) {
    let user_id = account.map(|account| account.user_id.to_string());
    raw::set(ACTIVE_KEY, account.map(|account| &*account.key));
    raw::set(TOKEN, account.map(|account| &*account.token));
    raw::set(USER_ID, user_id.as_deref());
    // The script in the page draws the grey window for somebody who is signed in, else the grey card.
    raw::set(GATEWAY_PREBOOT_SESSION, account.map(|_| "1"));
    if account.is_none() {
        raw::set(SHELL_HINT, None);
        raw::set(PREBOOT_NETWORK_HINT, None);
    }
}

fn stored_session() -> Option<(Id, Option<Str>)> {
    let read = |name: &str| raw::get(name).filter(|value| !matches!(value.as_str(), "" | "undefined" | "null"));
    let token = read(TOKEN).map(Str::from);
    let from_key = read(ACTIVE_KEY).and_then(|key| Id::parse(key.rsplit("::").next()?));
    let user_id = read(USER_ID).and_then(|id| Id::parse(&id));
    match (from_key, user_id) {
        (Some(key), Some(user)) if key != user => None,
        (key, user) => Some((key.or(user)?, token)),
    }
}

#[cfg(test)]
mod tests;
