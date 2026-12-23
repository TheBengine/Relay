// SPDX-License-Identifier: AGPL-3.0-or-later
// What fluxer_app/src/features/guild/components/modals/guild_tabs/{GuildEmojiTab,GuildStickersTab}.tsx have in common.

use base::wire::{Emoji, Sticker, User};
use base::{Id, Permissions};
use host::http::Error;
use state::expressions::guild_expression_tab_cache::{self as tab_cache, Subscription};
use state::expressions::{guild_emoji_commands, guild_sticker_commands};
use state::permissions::permission::On;
use state::{permission, users};
use std::future::Future;
use std::rc::Rc;
use ui::utils::Work;
use view::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchStatus {
    Pending,
    Success,
    Error,
}

pub trait Expression: Clone + PartialEq + 'static {
    fn id(&self) -> Id;
    fn list(guild_id: Id) -> impl Future<Output = Result<Vec<Self>, Error>>;
    fn seed(guild_id: Id, list: &[Self]);
    fn subscribe(guild_id: Id, listener: impl Fn(&Rc<[Self]>) + 'static) -> Subscription;
}
impl Expression for Emoji {
    fn id(&self) -> Id {
        self.id
    }
    fn list(guild_id: Id) -> impl Future<Output = Result<Vec<Self>, Error>> {
        guild_emoji_commands::list(guild_id)
    }
    fn seed(guild_id: Id, list: &[Self]) {
        tab_cache::seed_guild_emoji_cache(guild_id, list);
    }
    fn subscribe(guild_id: Id, listener: impl Fn(&Rc<[Self]>) + 'static) -> Subscription {
        tab_cache::subscribe_to_guild_emoji_updates(guild_id, listener)
    }
}
impl Expression for Sticker {
    fn id(&self) -> Id {
        self.id
    }
    fn list(guild_id: Id) -> impl Future<Output = Result<Vec<Self>, Error>> {
        guild_sticker_commands::list(guild_id)
    }
    fn seed(guild_id: Id, list: &[Self]) {
        tab_cache::seed_guild_sticker_cache(guild_id, list);
    }
    fn subscribe(guild_id: Id, listener: impl Fn(&Rc<[Self]>) + 'static) -> Subscription {
        tab_cache::subscribe_to_guild_sticker_updates(guild_id, listener)
    }
}

#[derive(Clone)]
pub struct Expressions<T: 'static> {
    /// The newest first.
    pub list: State<Vec<T>>,
    pub status: State<FetchStatus>,
    pub fetch: Callback<(), Work>,
    pub can_create: bool,
    can_manage: bool,
}
impl<T> Expressions<T> {
    pub fn can_modify(&self, uploader: Option<&User>) -> bool {
        self.can_manage || (self.can_create && uploader.is_some_and(|user| Some(user.id) == users().current_user_id()))
    }
}

/// Loads them and follows what others change.
pub fn use_expressions<T: Expression>(guild_id: Id) -> Expressions<T> {
    let list = use_state(Vec::<T>::new);
    let status = use_state(|| FetchStatus::Pending);
    let set = move |mut next: Vec<T>| {
        next.sort_by_key(|item| std::cmp::Reverse(item.id()));
        T::seed(guild_id, &next);
        list.set(next);
    };
    let fetch = use_callback(guild_id, move |()| {
        ui::utils::work(async move {
            status.set(FetchStatus::Pending);
            match T::list(guild_id).await {
                Ok(fetched) => {
                    set(fetched);
                    status.set(FetchStatus::Success);
                }
                Err(_) => status.set(FetchStatus::Error),
            }
        })
    });
    use_effect(guild_id, with!((fetch) move || view::spawn(fetch.call(()))));
    use_effect(guild_id, move || {
        let subscription = T::subscribe(guild_id, move |updated| set(updated.to_vec()));
        Some(Cleanup::new(move || drop(subscription)))
    });
    let can = |what| permission().can(what, On::Guild(guild_id));
    let (can_create, can_manage) = (can(Permissions::CREATE_EXPRESSIONS), can(Permissions::MANAGE_EXPRESSIONS));
    Expressions { list, status, fetch, can_create, can_manage }
}
