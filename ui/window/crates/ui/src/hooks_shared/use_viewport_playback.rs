// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useViewportPlayback.ts and platform/utils/ViewportPlaybackRegistry.ts

use super::near_viewport_surface::{resolve_observer_root, NEAR_VIEWPORT_SURFACE};
use std::cell::RefCell;
use ui_base::utils::shared_observers::{observe_intersection, ObserverOptions};
use view::prelude::*;
use web::IntersectionObserverEntry;

const VISIBLE_RATIO: f64 = 0.7;
const MAX_ROOT_HEIGHTS: f64 = 8.0;
const MAX_CONCURRENT: usize = 100;

struct Tracked {
    element: web::Element,
    toggle: Callback<bool>,
    on_screen: bool,
    playing: bool,
}

thread_local! {
    /// In the order in which they play: who came in at the lower edge stands first.
    static TRACKED: RefCell<Vec<Tracked>> = const { RefCell::new(Vec::new()) };
}

fn ratio_steps() -> Vec<f64> {
    let mut steps = vec![0.0, VISIBLE_RATIO];
    let mut ratio = VISIBLE_RATIO;
    while VISIBLE_RATIO / ratio < MAX_ROOT_HEIGHTS {
        ratio *= VISIBLE_RATIO;
        steps.push(ratio);
    }
    steps.sort_by(f64::total_cmp);
    steps
}

fn is_visible(entry: &IntersectionObserverEntry) -> bool {
    entry.is_intersecting()
        && (entry.intersection_ratio() >= VISIBLE_RATIO
            || entry.root_bounds().is_some_and(|root| {
                root.height() > 0.0 && entry.intersection_rect().height() >= root.height() * VISIBLE_RATIO
            }))
}

fn is_near_leading_edge(entry: &IntersectionObserverEntry) -> bool {
    entry.root_bounds().is_some_and(|root| {
        let seen = entry.intersection_rect();
        (seen.bottom() - root.bottom()).abs() < (seen.top() - root.top()).abs()
    })
}

fn playing(all: &[Tracked]) -> usize {
    all.iter().filter(|one| one.playing).count()
}

/// Whom to tell, and what.
type Told = Option<(Callback<bool>, bool)>;

fn entered(all: &mut Vec<Tracked>, element: &web::Element, leading: bool) -> [Told; 2] {
    let Some(at) = all.iter().position(|one| one.element == *element && !one.on_screen) else { return [None, None] };
    let mut one = all.remove(at);
    let play = leading || playing(all) < MAX_CONCURRENT;
    (one.on_screen, one.playing) = (true, play);
    let told = Some((one.toggle.clone(), play));
    let place = if leading { 0 } else { all.len() };
    all.insert(place, one);
    let mut stopped = None;
    if play && playing(all) > MAX_CONCURRENT {
        if let Some(last) = all.iter_mut().rev().find(|one| one.playing && one.element != *element) {
            last.playing = false;
            stopped = Some((last.toggle.clone(), false));
        }
    }
    [told, stopped]
}

fn start_next(all: &mut [Tracked]) -> Told {
    if playing(all) >= MAX_CONCURRENT {
        return None;
    }
    let next = all.iter_mut().find(|one| one.on_screen && !one.playing)?;
    next.playing = true;
    Some((next.toggle.clone(), true))
}

fn exited(all: &mut [Tracked], element: &web::Element) -> [Told; 2] {
    let Some(one) = all.iter_mut().find(|one| one.element == *element && one.on_screen) else { return [None, None] };
    (one.on_screen, one.playing) = (false, false);
    let told = Some((one.toggle.clone(), false));
    [told, start_next(all)]
}

fn tell(told: impl IntoIterator<Item = Told>) {
    told.into_iter().flatten().for_each(|(toggle, playing)| toggle.call(playing));
}

/// Whether something that moves may do so: most of it is seen, and not too many others play.
pub fn use_viewport_playback(element: Option<web::Element>) -> bool {
    let surface = use_context(&NEAR_VIEWPORT_SURFACE);
    let visible = use_state(|| false);
    use_effect((element.clone(), surface.clone()), move || {
        let Some(element) = element else {
            visible.set(false);
            return None;
        };
        let toggle = Callback::new(move |playing: bool| visible.set(playing));
        let one = Tracked { element: element.clone(), toggle, on_screen: false, playing: false };
        TRACKED.with_borrow_mut(|all| all.push(one));
        let options = ObserverOptions {
            root: resolve_observer_root(surface.as_ref(), &element),
            root_margin: Str::default(),
            threshold: ratio_steps(),
        };
        let watch = observe_intersection(&element, options, move |entry| {
            let node = entry.target();
            let told = TRACKED.with_borrow_mut(|all| {
                if is_visible(entry) {
                    entered(all, &node, is_near_leading_edge(entry))
                } else {
                    exited(all, &node)
                }
            });
            tell(told);
        });
        Some(Cleanup::new(move || {
            drop(watch);
            let next = TRACKED.with_borrow_mut(|all| {
                let at = all.iter().position(|one| one.element == element)?;
                let gone = all.remove(at);
                gone.playing.then(|| start_next(all)).flatten()
            });
            tell([next]);
            visible.set(false);
        }))
    });
    visible.get()
}
