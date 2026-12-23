// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useNearViewport.ts

use crate::utils::lru::Lru;
use std::cell::RefCell;
use ui_base::utils::shared_observers::{observe_intersection, ObserverOptions};
use view::prelude::*;

/// What scrolls the messages; the list gives it, as pictures below its edge would else count as far away.
pub static NEAR_VIEWPORT_SURFACE: Context<Option<Callback<(), Option<web::Element>>>> = Context::new(|| None);

thread_local! {
    static SEEN: RefCell<Lru<()>> = RefCell::new(Lru::new(1000, u64::MAX));
}

fn was_seen(key: &str) -> bool {
    !key.is_empty() && SEEN.with_borrow_mut(|seen| seen.get(key).is_some())
}

fn see(key: &Str) {
    if !key.is_empty() {
        SEEN.with_borrow_mut(|seen| seen.insert(key.clone(), (), 1));
    }
}

/// `resolveObserverRoot`: what scrolls, when the element stands in it.
pub(super) fn observer_root(surface: Option<&Callback<(), Option<web::Element>>>, element: &web::Element) -> Option<web::Element> {
    surface?.call(()).filter(|root| root != element && root.contains(Some(element)))
}

#[derive(Clone, PartialEq)]
pub struct NearViewport {
    /// For the `ref` of the element.
    pub element: Callback<Option<web::Element>>,
    /// Stays `true` once it was.
    pub is_near: bool,
}

/// Whether the element is within 300 pixels of what is seen. Something with this `key` that was near before is near at once.
pub fn use_near_viewport(key: Str) -> NearViewport {
    let surface = use_context(&NEAR_VIEWPORT_SURFACE);
    let element = use_state(|| None::<web::Element>);
    let near = use_state(|| was_seen(&key));
    let is_near = near.get();
    let set_element = use_callback((), move |node: Option<web::Element>| element.set(node));
    use_effect((is_near, key.clone()), with!((key) move || {
        if is_near {
            see(&key);
        }
    }));
    use_effect((element.get(), is_near, key.clone(), surface.clone()), move || {
        let element = element.get().filter(|_| !is_near)?;
        if was_seen(&key) {
            near.set(true);
            return None;
        }
        let root = observer_root(surface.as_ref(), &element);
        let options = ObserverOptions { root, root_margin: "300px".into(), threshold: Vec::new() };
        Some(observe_intersection(&element, options, move |entry| {
            if entry.is_intersecting() || entry.intersection_ratio() > 0.0 {
                see(&key);
                near.set(true);
            }
        }))
    });
    NearViewport { element: set_element, is_near }
}
