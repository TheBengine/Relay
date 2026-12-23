// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/hooks/useScrollSpy.ts and user/state/ScrollSpyContext.tsx

//! Which part of a long page is being read, and going to one.

use std::cell::RefCell;
use std::rc::Rc;
use view::prelude::*;
use web::Element;

const SCROLL_EPSILON: f64 = 2.0;
const SCROLL_OFFSET: f64 = 24.0;

/// Went there on purpose: it counts as the one being read until the page is scrolled.
#[derive(Clone, PartialEq)]
struct Pinned {
    id: Str,
    expected_scroll_top: f64,
}

#[derive(Clone, PartialEq)]
pub struct ScrollSpy {
    active_section_id: State<Option<Str>>,
    container: Option<HtmlElement>,
    pinned: Ref<Option<Pinned>>,
    pub section_ids: Rc<[Str]>,
}

static SCROLL_SPY: Context<Option<ScrollSpy>> = Context::new(|| None);

pub fn use_scroll_spy_context() -> Option<ScrollSpy> {
    use_context(&SCROLL_SPY)
}

/// `<ScrollSpyProvider value={use_scroll_spy(..)}>`
pub fn provide_scroll_spy(spy: ScrollSpy, children: Node) -> Node {
    SCROLL_SPY.provide(Some(spy), children)
}

fn section_element(container: &HtmlElement, id: &str) -> Option<Element> {
    dom::document().get_element_by_id(id).filter(|element| container.contains(Some(element)))
}
fn max_scroll_top(container: &HtmlElement) -> f64 {
    f64::from((container.scroll_height() - container.client_height()).max(0))
}
/// Where the section stands in the page.
fn top_of(container: &HtmlElement, element: &Element) -> f64 {
    dom::scroll_top(container) + element.get_bounding_client_rect().top() - container.get_bounding_client_rect().top()
}

/// How far down each section begins to count. Those too low to reach the top share the last stretch.
fn thresholds(sections: &[(Str, f64)], max: f64, client_height: f64) -> Vec<(Str, f64)> {
    let raw: Vec<_> = sections.iter().map(|(id, top)| (id.clone(), top - SCROLL_OFFSET)).collect();
    let first_unreachable = raw.iter().position(|(_, threshold)| *threshold > max - SCROLL_EPSILON);
    let (Some(first), Some((_, last)), true) = (first_unreachable, raw.last(), max > 0.0) else { return raw };
    let span = last - max;
    let floor = first.checked_sub(1).and_then(|before| raw.get(before)).map_or(0.0, |(_, threshold)| threshold.max(0.0).min(max));
    let zone = span.min((client_height - SCROLL_OFFSET).max(0.0)).min(max - floor);
    let shared = |threshold: f64| match span <= 0.0 {
        true => max,
        false => max - zone * (1.0 - ((threshold - max) / span).clamp(0.0, 1.0)),
    };
    raw.iter().enumerate().map(|(at, (id, threshold))| (id.clone(), if at < first { *threshold } else { shared(*threshold) })).collect()
}

impl ScrollSpy {
    /// Followed while drawing.
    pub fn active_section_id(&self) -> Option<Str> {
        self.active_section_id.get()
    }

    /// `false`: the page does not have it (yet).
    pub fn scroll_to_section(&self, id: &str) -> bool {
        let Some(container) = &self.container else { return false };
        let Some(element) = section_element(container, id) else { return false };
        let target = (top_of(container, &element) - SCROLL_OFFSET).max(0.0).min(max_scroll_top(container));
        self.pinned.set(Some(Pinned { id: Str::from(id.to_string()), expected_scroll_top: target }));
        container.scroll_to_with_x_and_y(0.0, target);
        self.active_section_id.set(Some(Str::from(id.to_string())));
        true
    }
}

/// What the watching keeps between frames.
#[derive(Default)]
struct Measured {
    tops: Vec<(Str, f64)>,
    thresholds: Vec<(Str, f64)>,
    observed: Vec<Element>,
    should_measure: bool,
    frame: Option<Frame>,
    sizes: Option<ResizeWatch>,
}

pub fn use_scroll_spy(section_ids: Rc<[Str]>, container: Option<HtmlElement>) -> ScrollSpy {
    let active_section_id = use_state(|| section_ids.first().cloned());
    let pinned = use_ref(|| None::<Pinned>);
    let spy = ScrollSpy { active_section_id, container, pinned, section_ids };
    let watched = spy.clone();
    use_effect((spy.section_ids.clone(), spy.container.clone()), move || watch(watched));
    spy
}

fn watch(spy: ScrollSpy) -> Option<impl FnOnce()> {
    let ScrollSpy { active_section_id: active, container, pinned, section_ids } = spy;
    pinned.set(None);
    let first = section_ids.first().cloned();
    let Some(container) = container.filter(|_| !section_ids.is_empty()) else {
        active.set(first);
        return None;
    };
    if !rx::untracked(|| active.get()).is_some_and(|active| section_ids.contains(&active)) {
        active.set(first.clone());
    }
    let measured = Rc::new(RefCell::new(Measured::default()));

    let apply_active = {
        let (container, measured) = (container.clone(), Rc::clone(&measured));
        move || {
            let scroll_top = dom::scroll_top(&container);
            if let Some(there) = pinned.get() {
                if (scroll_top - there.expected_scroll_top).abs() <= SCROLL_EPSILON {
                    active.set(Some(there.id));
                    return;
                }
                pinned.set(None);
            }
            let measured = measured.borrow();
            let passed = measured.thresholds.iter().take_while(|(_, threshold)| *threshold <= scroll_top + SCROLL_EPSILON).last();
            let next = passed.or(measured.thresholds.first()).map(|(id, _)| id.clone()).or_else(|| first.clone());
            drop(measured);
            active.set(next);
        }
    };
    let measure = {
        let (container, measured) = (container.clone(), Rc::clone(&measured));
        move || {
            let elements: Vec<_> = section_ids.iter().filter_map(|id| Some((id.clone(), section_element(&container, id)?))).collect();
            let mut tops: Vec<_> = elements.iter().map(|(id, element)| (id.clone(), top_of(&container, element))).collect();
            tops.sort_by(|(_, a), (_, b)| a.total_cmp(b));
            {
                let mut measured = measured.borrow_mut();
                measured.thresholds = thresholds(&tops, max_scroll_top(&container), f64::from(container.client_height()));
                measured.tops = tops;
                let Measured { observed, sizes, .. } = &mut *measured;
                if let Some(sizes) = sizes {
                    for (_, element) in &elements {
                        if !observed.contains(element) {
                            sizes.observer().observe(element);
                            observed.push(element.clone());
                        }
                    }
                    observed.retain(|element| {
                        let stays = container.contains(Some(element));
                        if !stays {
                            sizes.observer().unobserve(element);
                        }
                        stays
                    });
                }
            }
            // The page grew or shrank above the place that was asked for: stay with it.
            if let Some(there) = pinned.get() {
                let top = measured.borrow().tops.iter().find(|(id, _)| *id == there.id).map(|(_, top)| *top);
                if let Some(top) = top {
                    let target = (top - SCROLL_OFFSET).max(0.0).min(max_scroll_top(&container));
                    if (target - there.expected_scroll_top).abs() > SCROLL_EPSILON {
                        pinned.set(Some(Pinned { expected_scroll_top: target, ..there }));
                        container.scroll_to_with_x_and_y(0.0, target);
                    }
                }
            }
        }
    };
    let update: Rc<dyn Fn()> = Rc::new({
        let measured = Rc::clone(&measured);
        move || {
            measured.borrow_mut().frame = None;
            if std::mem::take(&mut measured.borrow_mut().should_measure) {
                measure();
            }
            apply_active();
        }
    });
    let schedule = {
        let measured = Rc::clone(&measured);
        move |needs_measure: bool| {
            let mut now = measured.borrow_mut();
            now.should_measure |= needs_measure;
            if now.frame.is_none() {
                let update = Rc::clone(&update);
                now.frame = Some(Frame::next(move |_| update()));
            }
        }
    };
    let sizes = ResizeWatch::new(&[&container], with!((schedule) move |_| schedule(true)));
    measured.borrow_mut().sizes = Some(sizes);
    schedule(true);
    let scrolled = Listener::with(&container, "scroll", Listen::PASSIVE, with!((schedule) move |_: web::Event| schedule(false)));
    let resized = Listener::new(&dom::window(), "resize", move |_: web::Event| schedule(true));
    Some(move || {
        drop((scrolled, resized));
        // Taken out first: what they hold leads back to `measured`.
        let gone = std::mem::take(&mut *measured.borrow_mut());
        drop(gone);
    })
}

#[cfg(test)]
mod tests {
    use super::{thresholds, Str};

    #[test]
    fn the_last_ones_share_what_is_left() {
        let sections: Vec<(Str, f64)> = [("a", 24.0), ("b", 524.0), ("c", 924.0), ("d", 1124.0)].map(|(id, top)| (id.into(), top)).into();
        let at = |max| thresholds(&sections, max, 424.0).into_iter().map(|(_, at)| at).collect::<Vec<_>>();
        assert_eq!(at(2000.0), [0.0, 500.0, 900.0, 1100.0]);
        assert_eq!(at(700.0), [0.0, 500.0, 600.0, 700.0]);
        assert_eq!(at(0.0), [0.0, 500.0, 900.0, 1100.0]);
    }
}
