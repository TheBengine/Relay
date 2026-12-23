// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useCountedSetStore.ts

use base::Id;
use state::messaging::counted_set_manager::{CountedItem, CountedSetManager, FetchStatus};
use state::User;
use std::rc::Rc;
use view::prelude::*;

pub struct CountedSetUsersPage {
    pub users: Rc<[Rc<User>]>,
    pub is_loading: bool,
    pub has_more: bool,
    pub load_more: Callback,
}

/// Who stands behind one item of a message. Asks `fetch_first_page` where too few are known.
pub fn use_counted_set_users_page<K: CountedItem + Clone + 'static>(
    store: &CountedSetManager<K>,
    message_id: Id,
    item: Option<K>,
    total_count: u32,
    initial_limit: u32,
    fetch_first_page: impl Fn(K) + 'static,
    fetch_next_page: impl Fn(K) + 'static,
) -> CountedSetUsersPage {
    let (users, status, has_more, fetched_limit) = match &item {
        Some(item) => (
            store.get_users(message_id, item),
            store.get_fetch_status(message_id, item),
            store.get_has_more(message_id, item),
            store.get_initial_fetch_limit(message_id, item),
        ),
        None => (Rc::from([]), FetchStatus::Idle, false, 0),
    };
    let desired = initial_limit.min(total_count);
    let is_wanted = match status {
        FetchStatus::Pending => false,
        FetchStatus::Idle => true,
        FetchStatus::Success => fetched_limit < desired && users.len() < desired as usize,
        FetchStatus::Error => false,
    };
    let key = item.as_ref().map(K::key_of);
    let first = item.clone();
    use_effect((is_wanted, total_count, key), move || {
        if let Some(item) = first.filter(|_| is_wanted && total_count > 0) {
            fetch_first_page(item);
        }
    });
    let load_more = Callback::new(move |()| {
        if let Some(item) = item.clone() {
            fetch_next_page(item);
        }
    });
    CountedSetUsersPage { users, is_loading: status == FetchStatus::Pending, has_more, load_more }
}
