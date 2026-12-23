// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/UnreadChannelOrder.ts

use crate::hooks_shared::Shared;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use view::prelude::*;

const UNREAD_REFREEZE_COOLDOWN_MS: f64 = 10_000.0;

/// The order in which channels were unread at one moment, by their id.
pub trait FrozenUnreadOrder {
    fn order(&self) -> &FxHashMap<base::Id, usize>;
}

fn select_frozen_unread_channels<T: Clone>(
    order: &FxHashMap<base::Id, usize>,
    live: &[T],
    id: fn(&T) -> base::Id,
) -> Vec<T> {
    let mut held: Vec<(usize, T)> =
        live.iter().filter_map(|channel| Some((*order.get(&id(channel))?, channel.clone()))).collect();
    held.sort_by_key(|(index, _)| *index);
    held.into_iter().map(|(_, channel)| channel).collect()
}

struct Snapshot<S>(Rc<S>);
impl<S> Clone for Snapshot<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<S> PartialEq for Snapshot<S> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The unread channels in the order they had when the list was opened: reading one takes it out and
/// moves no other. A new order is taken when all are read, at most every ten seconds.
pub fn use_frozen_unread_order<S, T>(
    take_snapshot: impl Fn() -> S + 'static,
    live: Shared<T>,
    id: fn(&T) -> base::Id,
) -> (Rc<S>, Shared<T>)
where
    S: FrozenUnreadOrder + 'static,
    T: Clone + 'static,
{
    let snapshot = use_state(|| Snapshot(Rc::new(take_snapshot())));
    let cooldown_attempt = use_state(|| 0u32);
    let snapshot_taken_at = use_ref(js_sys::Date::now);
    let has_shown_frozen_list = use_ref(|| false);
    let shown = snapshot.get();
    let channels = use_memo((shown.clone(), live.clone()), || {
        Shared::new(select_frozen_unread_channels(shown.0.order(), &live, id))
    });
    use_effect(
        (channels.clone(), shown.clone(), cooldown_attempt.get()),
        with!((channels, shown) move || {
            if !channels.is_empty() {
                has_shown_frozen_list.set(true);
                return None;
            }
            let next = Snapshot(Rc::new(take_snapshot()));
            if next.0.order().is_empty() {
                if !shown.0.order().is_empty() {
                    snapshot.set(next);
                }
                return None;
            }
            if has_shown_frozen_list.get() {
                let held_for = js_sys::Date::now() - snapshot_taken_at.get();
                if held_for < UNREAD_REFREEZE_COOLDOWN_MS {
                    let rest = (UNREAD_REFREEZE_COOLDOWN_MS - held_for) as i32;
                    return Some(Timer::after(rest, move || cooldown_attempt.update(|attempt| *attempt += 1)));
                }
            }
            snapshot_taken_at.set(js_sys::Date::now());
            has_shown_frozen_list.set(false);
            snapshot.set(next);
            None
        }),
    );
    (shown.0, channels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::Id;

    #[test]
    fn keeps_the_frozen_order() {
        let order = [(Id(3), 0), (Id(1), 1), (Id(2), 2)].into_iter().collect();
        assert_eq!(select_frozen_unread_channels(&order, &[Id(1), Id(4), Id(3)], |id| *id), [Id(3), Id(1)]);
    }
}
