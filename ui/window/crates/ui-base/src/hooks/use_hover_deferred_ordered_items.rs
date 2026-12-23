// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/UseHoverDeferredOrderedItems.ts

use std::rc::Rc;
use view::prelude::*;

fn in_current_order<T: Clone, K: PartialEq>(current: &[T], next: &[T], key: impl Fn(&T) -> K) -> Vec<T> {
    // As in a map: of two with the same key the last counts.
    let find = |wanted: &K| next.iter().rev().find(|item| key(item) == *wanted);
    let mut merged: Vec<T> = current.iter().filter_map(|item| find(&key(item)).cloned()).collect();
    let seen: Vec<K> = merged.iter().map(&key).collect();
    merged.extend(next.iter().filter(|item| !seen.contains(&key(item))).cloned());
    merged
}

/// A list that does not move under the pointer: while `is_hovering` new things come at the end and the order
/// stays, also afterwards, until the order of `items` or `release_token` changes the next time.
pub fn use_hover_deferred_ordered_items<T, K, R>(
    items: Rc<Vec<T>>,
    key: impl Fn(&T) -> K + 'static,
    is_hovering: bool,
    release_token: R,
) -> Rc<Vec<T>>
where
    T: Clone + PartialEq + 'static,
    K: Clone + PartialEq + 'static,
    R: Clone + PartialEq + 'static,
{
    let visible = use_state(|| items.clone());
    let keys: Vec<K> = items.iter().map(&key).collect();
    let last_source = use_ref(|| (keys.clone(), release_token.clone()));
    let has_deferred_order = use_ref(|| false);
    use_layout_effect((is_hovering, items.clone(), release_token.clone()), move || {
        let source = (keys, release_token);
        let source_changed = last_source.with(|last| *last != source);
        last_source.set(source);
        let current = rx::untracked(|| visible.get());
        let next = if is_hovering || (has_deferred_order.get() && !source_changed) {
            has_deferred_order.set(true);
            Rc::new(in_current_order(&current, &items, key))
        } else {
            has_deferred_order.set(false);
            items
        };
        visible.set(next);
    });
    visible.get()
}
