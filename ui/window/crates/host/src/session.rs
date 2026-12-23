// STUB until the real one lands from the connection thread.
use base::{Id, Str};

#[derive(Default)]
pub struct Session {
    token: rx::Obs<Option<Str>>,
    user_id: rx::Obs<Option<Id>>,
    account_key: rx::Obs<Option<Str>>,
}
rx::store!(pub fn session() -> Session = Session::default(););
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
    /// STUB: after a change of password the server gives a new token. It counts from now on for requests, for the live
    /// connection, and `auth_session_id_hash` names the new login.
    pub fn renew(&self, token: Str, _auth_session_id_hash: Option<Str>) {
        self.token.set(Some(token));
    }
    /// STUB: the password that was asked for (sudo) does not count any longer.
    pub fn clear_sudo_token(&self) {}
    /// STUB only: tests sign in with it.
    pub fn sign_in_for_test(&self, user: Id) {
        self.user_id.set(Some(user));
        self.account_key.set(Some("test".into()));
    }
}
