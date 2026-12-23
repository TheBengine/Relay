// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/UseHoverDeferredOrderedItems.ts

use super::Shared;
use rustc_hash::{FxHashMap, FxHashSet};
use std::hash::Hash;
use view::prelude::*;

pub struct HoverDeferredOrder<T, K, R> {
    pub items: Shared<T>,
    pub get_key: fn(&T) -> K,
    /// `===` for two items.
    pub same: fn(&T, &T) -> bool,
    pub is_hovering_dynamic_item: bool,
    /// The new order also comes when this changes, even if the keys are the old ones.
    pub release_token: R,
}

fn merge_items_in_current_order<T: Clone, K: Eq + Hash>(current: &[T], next: &[T], get_key: fn(&T) -> K) -> Vec<T> {
    let next_by_key: FxHashMap<K, &T> = next.iter().map(|item| (get_key(item), item)).collect();
    let mut seen = FxHashSet::default();
    let mut merged = Vec::with_capacity(next.len());
    for item in current {
        if let Some(next_item) = next_by_key.get(&get_key(item)) {
            merged.push(T::clone(next_item));
            seen.insert(get_key(item));
        }
    }
    merged.extend(next.iter().filter(|item| !seen.contains(&get_key(item))).cloned());
    merged
}

/// The items in their order, except that nothing moves under the pointer: while one is
/// hovered, and afterwards until the source changes, the present order stays.
pub fn use_hover_deferred_ordered_items<T, K, R>(options: HoverDeferredOrder<T, K, R>) -> Shared<T>
where
    T: Clone + 'static,
    K: Eq + Hash + Clone + 'static,
    R: Clone + PartialEq + 'static,
{
    let HoverDeferredOrder { items, get_key, same, is_hovering_dynamic_item, release_token } = options;
    let visible_items = use_state(|| items.clone());
    let order_keys = use_memo(items.clone(), || items.iter().map(get_key).collect::<Vec<K>>());
    let last_source = use_ref(|| (order_keys.clone(), release_token.clone()));
    let has_deferred_order = use_ref(|| false);
    use_layout_effect((is_hovering_dynamic_item, items.clone(), release_token.clone()), move || {
        let source = (order_keys, release_token);
        let source_changed = last_source.replace(source.clone()) != source;
        let current = rx::untracked(|| visible_items.get());
        let next = if is_hovering_dynamic_item || (has_deferred_order.get() && !source_changed) {
            has_deferred_order.set(true);
            merge_items_in_current_order(&current, &items, get_key).into()
        } else {
            has_deferred_order.set(false);
            items
        };
        let unchanged = current.len() == next.len() && current.iter().zip(next.iter()).all(|(a, b)| same(a, b));
        if !unchanged {
            visible_items.set(next);
        }
    });
    visible_items.get()
}

#[cfg(test)]
mod tests {
    use super::merge_items_in_current_order;

    #[test]
    fn keeps_places_and_adds_behind() {
        let key = |item: &(u32, char)| item.0;
        let current = [(1, 'a'), (2, 'b'), (3, 'c')];
        let next = [(4, 'd'), (3, 'C'), (1, 'A')];
        assert_eq!(merge_items_in_current_order(&current, &next, key), [(1, 'A'), (3, 'C'), (4, 'd')]);
    }
}
