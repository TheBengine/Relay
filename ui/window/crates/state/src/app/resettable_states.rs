// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/state/ResettableStates.ts

//! What is forgotten when another account comes.

use host::log::Logger;
use std::cell::RefCell;

const LOGGER: Logger = Logger::new("ResettableStates");

thread_local! {
    static RESETS: RefCell<Vec<(&'static str, fn())>> = const { RefCell::new(Vec::new()) };
}

/// `name` tells the stores apart, so that each is registered once. Call it in the `start()` of the store.
pub fn register(name: &'static str, reset: fn()) {
    let added = RESETS.with_borrow_mut(|resets| {
        let new = !resets.iter().any(|(known, _)| *known == name);
        if new {
            resets.push((name, reset));
        }
        new
    });
    if !added {
        LOGGER.warn(format!("Resettable state already has a registration owner: {name}"));
    }
}

/// In the order in which they were registered.
pub fn reset_all() {
    let resets = RESETS.with_borrow(Clone::clone);
    rx::batch(|| {
        for (_, reset) in resets {
            reset();
        }
    });
}

/// `reason`: `logout` or `account-switch`.
pub fn prepare_for_account_transition(reason: &str) {
    LOGGER.debug(format!("Resetting registered stores for account transition {reason}"));
    reset_all();
}
