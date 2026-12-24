// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/CountedSetUsersFetch.ts

use super::counted_set_manager::{CountedItem, CountedSetManager, FetchMode, FetchStatus};
use super::reaction_users_state_machine::FetchSuccess;
use base::{wire, Id};
use host::http::Error;
use std::future::Future;

#[derive(Clone, Debug, Default)]
pub struct CountedSetUsersPage {
    pub items: Vec<wire::User>,
    pub has_more: Option<bool>,
    /// `Some(None)`: nobody comes after these.
    pub next_after: Option<Option<Id>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountedSetUsersFetchOptions {
    pub limit: Option<u32>,
    pub after: Option<Id>,
    pub total_count: Option<u32>,
}

/// `request` is given `limit` and `after`.
pub async fn fetch_counted_set_users<K: CountedItem, F>(
    store: &'static CountedSetManager<K>,
    message_id: Id,
    item: &K,
    options: CountedSetUsersFetchOptions,
    request: impl FnOnce(Option<u32>, Option<Id>) -> F,
) -> Result<Vec<wire::User>, Error>
where
    F: Future<Output = Result<CountedSetUsersPage, Error>>,
{
    let CountedSetUsersFetchOptions { limit, after, total_count } = options;
    let request_id = store.handle_fetch_pending(message_id, item);
    match request(limit, after).await {
        Ok(page) => {
            let success = FetchSuccess {
                mode: if after.is_some() { FetchMode::Append } else { FetchMode::Replace },
                users: &page.items,
                requested_limit: limit,
                response_has_more: page.has_more,
                total_count,
                request_id: Some(request_id),
                next_after: page.next_after,
            };
            store.handle_fetch_success(message_id, item, success);
            Ok(page.items)
        }
        Err(error) => {
            store.handle_fetch_error(message_id, item, Some(request_id));
            Err(error)
        }
    }
}

pub async fn load_more_counted_set_users<K: CountedItem, F>(
    store: &'static CountedSetManager<K>,
    message_id: Id,
    item: &K,
    limit: u32,
    total_count: Option<u32>,
    request: impl FnOnce(Option<u32>, Option<Id>) -> F,
) where
    F: Future<Output = Result<CountedSetUsersPage, Error>>,
{
    let after = rx::untracked(|| {
        let may = store.get_fetch_status(message_id, item) != FetchStatus::Pending && store.get_has_more(message_id, item);
        store.get_last_user_id(message_id, item).filter(|_| may)
    });
    if after.is_some() {
        let options = CountedSetUsersFetchOptions { limit: Some(limit), after, total_count };
        let _ = fetch_counted_set_users(store, message_id, item, options, request).await;
    }
}
