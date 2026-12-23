// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/FloatingUnreadIndicators.tsx (useFloatingUnreadTargetRegistry)

use rustc_hash::FxHashMap;
use view::prelude::*;
use view::web::Element;

/// Which element shows which target. `Copy`:
/// `ref={registry.register("guild-12")}`, `registry.get_target_node("guild-12")`.
#[derive(Clone, Copy, PartialEq)]
pub struct FloatingUnreadTargetRegistry {
    nodes: Ref<FxHashMap<Str, HtmlElement>>,
    callbacks: Ref<FxHashMap<Str, Callback<Option<Element>>>>,
}

pub fn use_floating_unread_target_registry() -> FloatingUnreadTargetRegistry {
    FloatingUnreadTargetRegistry { nodes: use_ref(FxHashMap::default), callbacks: use_ref(FxHashMap::default) }
}

impl FloatingUnreadTargetRegistry {
    /// The same function for the same target, always.
    pub fn register(self, id: impl Into<Str>) -> Callback<Option<Element>> {
        let id = id.into();
        if let Some(cached) = self.callbacks.with(|callbacks| callbacks.get(&id).cloned()) {
            return cached;
        }
        let callback = Callback::new(with!((id) move |node: Option<Element>| {
            self.nodes.update(|nodes| match node {
                Some(node) => nodes.insert(id.clone(), node.unchecked_into()),
                None => nodes.remove(&id),
            });
        }));
        self.callbacks.update(|callbacks| callbacks.insert(id, callback.clone()));
        callback
    }

    pub fn get_target_node(self, id: &str) -> Option<HtmlElement> {
        self.nodes.with(|nodes| nodes.get(id).cloned())
    }
}
