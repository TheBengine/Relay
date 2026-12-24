// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/hooks/useNearViewport.ts

//! Pictures and films are fetched only once they come near what is shown, or were on the screen before the restart.

use super::attachment_urls;
use markdown_ast::Lru;
use std::cell::RefCell;
use ui::utils::image_cache_utils::was_shown_before_restart;
use ui_base::utils::shared_observers::{observe_intersection, ObserverOptions};
use view::prelude::*;
use view::web::Element;

const DEFAULT_ROOT_MARGIN: &str = "300px";
const REMEMBERED_VIEWPORT_KEY_LIMIT: usize = 1000;

thread_local! {
    static REMEMBERED: RefCell<Lru<Str, ()>> = RefCell::default();
}

/// Answers the element that scrolls. Around what is drawn inside: `NEAR_VIEWPORT_SURFACE.provide(resolve, ...)`.
pub type ScrollSurfaceResolver = Callback<(), Option<Element>>;

pub use ui::hooks_shared::{resolve_observer_root, NEAR_VIEWPORT_SURFACE};

fn is_remembered(key: &Str) -> bool {
    REMEMBERED.with_borrow_mut(|all| all.get(key).is_some())
}
fn remember(key: &Str) {
    REMEMBERED.with_borrow_mut(|all| {
        all.set(key.clone(), ());
        if all.len() > REMEMBERED_VIEWPORT_KEY_LIMIT {
            all.pop_oldest();
        }
    });
}

#[derive(Clone, PartialEq)]
pub struct NearViewportOptions {
    pub disabled: bool,
    /// The address: what was near once is loaded at once the next time.
    pub remember_key: Option<Str>,
    pub root_margin: Str,
    pub threshold: Vec<f64>,
}
impl Default for NearViewportOptions {
    fn default() -> Self {
        let root_margin = DEFAULT_ROOT_MARGIN.into();
        Self { disabled: false, remember_key: None, root_margin, threshold: vec![0.0] }
    }
}

#[derive(Clone, PartialEq)]
pub struct NearViewport {
    /// `ref={near.node}`
    pub node: Callback<Option<Element>>,
    pub is_near_viewport: bool,
}

/// With the address as its key alone, as pictures and films ask.
pub fn use_near_viewport_of(address: Str) -> NearViewport {
    use_near_viewport(NearViewportOptions { remember_key: Some(address), ..Default::default() })
}

pub fn use_near_viewport(options: NearViewportOptions) -> NearViewport {
    let NearViewportOptions { disabled, remember_key, root_margin, threshold } = options;
    let remember_key = remember_key.filter(|key| !key.is_empty());
    let surface = use_context(&NEAR_VIEWPORT_SURFACE);
    let key = remember_key.as_ref().map(|key| attachment_urls::strip_signature(key));
    let element = use_state(|| None::<Element>);
    let was_shown = remember_key.as_ref().is_some_and(|key| was_shown_before_restart(key));
    let near = use_state(|| disabled || was_shown || key.as_ref().is_some_and(is_remembered));
    let node = use_callback((), move |node| element.set(node));
    let is_near = near.get();
    use_effect(disabled, move || {
        if disabled {
            near.set(true);
        }
    });
    use_effect(
        (disabled, is_near, key.clone()),
        with!((key) move || {
            if let Some(key) = key.filter(|_| is_near && !disabled) {
                remember(&key);
            }
        }),
    );
    let shown = element.get();
    use_effect((disabled, shown.clone(), is_near, key.clone(), surface.clone(), root_margin.clone(), threshold.clone()), move || {
        let element = shown.filter(|_| !disabled && !is_near)?;
        if key.as_ref().is_some_and(is_remembered) {
            near.set(true);
            return None;
        }
        let root = resolve_observer_root(surface.as_ref(), &element);
        Some(observe_intersection(&element, ObserverOptions { root, root_margin, threshold }, move |entry| {
            if !entry.is_intersecting() && entry.intersection_ratio() <= 0.0 {
                return;
            }
            // The effect ends with the next drawing and stops watching.
            key.iter().for_each(remember);
            near.set(true);
        }))
    });
    let load_started = use_ref(|| false);
    let is_waiting_for_url = !load_started.get()
        && remember_key.is_some_and(|key| attachment_urls::fresh_when_ready(&key, false).is_none());
    let is_ready = is_near && !is_waiting_for_url;
    if is_ready {
        load_started.set(true);
    }
    NearViewport { node, is_near_viewport: is_ready }
}
