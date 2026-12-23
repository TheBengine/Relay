// SPDX-License-Identifier: AGPL-3.0-or-later

//! Who is signed in.

use crate::listeners::{Listeners, Subscription};
use base::Id;
use rx::Obs;
use view::Str;

pub struct Session {
    token: Obs<Option<Str>>,
    user_id: Obs<Option<Id>>,
    account_key: Obs<Option<Str>>,
    invalidated: Listeners<()>,
}

rx::store! {
    pub fn session() -> Session = Session {
        token: Obs::new(None),
        user_id: Obs::new(None),
        account_key: Obs::new(None),
        invalidated: Listeners::new(),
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
    pub fn is_authenticated(&self) -> bool {
        self.token().is_some()
    }

    /// The server no longer accepts the token.
    pub fn on_invalidated(&'static self, run: impl Fn() + 'static) -> Subscription {
        self.invalidated.add(move |()| run())
    }

    pub(crate) fn token_refused(&self) {
        self.invalidated.tell(&());
    }

    /// For tests: somebody is signed in.
    pub fn pretend(&self, user_id: Id, token: &str) {
        rx::batch(|| {
            self.account_key.set(Some(format!("test:{user_id}").into()));
            self.user_id.set(Some(user_id));
            self.token.set(Some(token.to_string().into()));
        });
    }
}
