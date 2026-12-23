// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/hooks/useTextOverflow.ts and features/app/hooks/useTextOverflow.ts

use crate::utils::js::strings;
use crate::utils::observe_resize;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use view::prelude::*;
use view::web::{Element, Event, Window};
use view::MutationWatch;
use wasm_bindgen::prelude::Closure;

const OVERFLOW_EPSILON_PX: f64 = 1.0;

fn is_meaningfully_greater(measured: f64, available: f64) -> bool {
    measured - available > OVERFLOW_EPSILON_PX
}

fn overflows(element: &Element, horizontal: bool, vertical: bool) -> bool {
    (horizontal && element.scroll_width() - element.client_width() > 1)
        || (vertical && element.scroll_height() - element.client_height() > 1)
}

fn range_width(element: &Element) -> f64 {
    let range = element.owner_document().and_then(|document| document.create_range().ok());
    range.filter(|range| range.select_node_contents(element).is_ok()).map_or(0.0, |range| range.get_bounding_client_rect().width())
}

/// A copy of the text that may be as wide as it likes.
struct Natural {
    copy: HtmlElement,
    read: Box<dyn FnOnce(f64)>,
}

const FREE: [(&str, &str); 17] = [
    ("position", "absolute"),
    ("left", "-100000px"),
    ("top", "-100000px"),
    ("display", "inline-block"),
    ("width", "auto"),
    ("min-width", "0"),
    ("max-width", "none"),
    ("height", "auto"),
    ("max-height", "none"),
    ("overflow", "visible"),
    ("overflow-x", "visible"),
    ("overflow-y", "visible"),
    ("white-space", "nowrap"),
    ("text-overflow", "clip"),
    ("visibility", "hidden"),
    ("pointer-events", "none"),
    ("z-index", "-1"),
];

fn natural_copy(element: &Element) -> Option<HtmlElement> {
    let style = element.owner_document()?.default_view()?.get_computed_style(element).ok()??;
    let value = |name: &str| style.get_property_value(name).unwrap_or_default();
    if value("text-overflow") == "clip" && !matches!(value("white-space").as_str(), "nowrap" | "pre") {
        return None;
    }
    let copy: HtmlElement = element.clone_node_with_deep(true).ok()?.unchecked_into();
    let own = copy.style();
    for name in ["font", "font-kerning", "letter-spacing", "line-height", "text-transform", "word-spacing"] {
        let _ = own.set_property(name, &value(name));
    }
    for (name, value) in FREE {
        let _ = own.set_property(name, value);
    }
    Some(copy)
}

type Check = Rc<dyn Fn() -> Option<Natural>>;
type Batch = Rc<RefCell<Vec<Weak<dyn Fn() -> Option<Natural>>>>>;

thread_local! {
    static PENDING: RefCell<Vec<(Window, Batch)>> = const { RefCell::new(Vec::new()) };
}

/// All that are asked for before the next frame measure together, so that the page is laid out once.
/// Dropping `check` calls it off.
fn schedule(window: &Window, check: &Check) {
    let known = PENDING.with_borrow(|all| all.iter().find(|(known, _)| known == window).map(|(_, batch)| batch.clone()));
    let batch = known.unwrap_or_else(|| {
        let batch = Batch::default();
        PENDING.with_borrow_mut(|all| all.push((window.clone(), batch.clone())));
        let (owner, waiting) = (window.clone(), batch.clone());
        let run = Closure::once_into_js(move || rx::batch(|| run_batch(&owner, &waiting)));
        let _ = window.request_animation_frame(run.unchecked_ref());
        batch
    });
    batch.borrow_mut().push(Rc::downgrade(check));
}

fn run_batch(window: &Window, batch: &Batch) {
    PENDING.with_borrow_mut(|all| all.retain(|(known, _)| known != window));
    let checks = batch.take();
    let measurements: Vec<Natural> =
        checks.iter().filter_map(Weak::upgrade).filter_map(|check| check()).collect();
    for Natural { copy, .. } in &measurements {
        if let Some(body) = copy.owner_document().and_then(|document| document.body()) {
            let _ = body.append_child(copy);
        }
    }
    let sizes: Vec<f64> = measurements
        .iter()
        .map(|Natural { copy, .. }| f64::from(copy.scroll_width()).max(copy.get_bounding_client_rect().width()))
        .collect();
    let (copies, reads): (Vec<_>, Vec<_>) = measurements.into_iter().map(|natural| (natural.copy, natural.read)).unzip();
    for copy in copies {
        copy.remove();
    }
    reads.into_iter().zip(sizes).for_each(|(read, size)| read(size));
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextOverflow {
    pub check_vertical: bool,
    /// Also finds text that is cut off with an ellipsis though the element does not say it overflows.
    pub measure_text_range: bool,
}

/// Whether the text in `element` is cut off. `content` is what it says: measured again when it changes; `None` never overflows.
/// `let cut = use_text_overflow(name, Some(&user.name), TextOverflow::default())`
pub fn use_text_overflow(element: impl Into<ElementRef>, content: Option<&str>, options: TextOverflow) -> bool {
    let element = element.into();
    let is_overflowing = use_state(|| false);
    let content = content.filter(|content| !content.is_empty()).map(str::to_owned);
    use_effect((element.clone(), content.clone(), options), move || {
        let found = element.get().filter(|_| content.is_some());
        let Some((element, window)) = found.and_then(|e| Some((e.clone(), e.owner_document()?.default_view()?))) else {
            is_overflowing.set(false);
            return None;
        };
        let scheduled = Rc::new(Cell::new(false));
        let check: Check = Rc::new_cyclic(|this: &Weak<_>| {
            let (element, scheduled, this) = (element.clone(), scheduled.clone(), this.clone() as Weak<dyn Fn() -> Option<Natural>>);
            move || {
                scheduled.set(false);
                if overflows(&element, true, options.check_vertical) {
                    is_overflowing.set(true);
                    return None;
                }
                if !options.measure_text_range {
                    is_overflowing.set(false);
                    return None;
                }
                let client_width = f64::from(element.client_width());
                let available =
                    if client_width > 0.0 { client_width } else { element.get_bounding_client_rect().width() };
                if is_meaningfully_greater(range_width(&element), available) {
                    is_overflowing.set(true);
                    return None;
                }
                let Some(copy) = natural_copy(&element) else {
                    is_overflowing.set(false);
                    return None;
                };
                let this = this.clone();
                Some(Natural {
                    copy,
                    read: Box::new(move |natural| {
                        if this.strong_count() > 0 {
                            is_overflowing.set(is_meaningfully_greater(natural, available));
                        }
                    }),
                })
            }
        });
        // Holds `check` weakly: it ends with the effect.
        let weak = Rc::downgrade(&check);
        let ask = move || {
            if let Some(check) = weak.upgrade().filter(|_| !scheduled.replace(true)) {
                schedule(&window, &check);
            }
        };
        ask();
        let resized = observe_resize(&element, with!((ask) move |_: &web::ResizeObserverEntry| ask()));
        let init = web::MutationObserverInit::new();
        init.set_attributes(true);
        init.set_attribute_filter(&strings(&["alt", "class", "src", "style"]));
        init.set_child_list(true);
        init.set_character_data(true);
        init.set_subtree(true);
        let changed = MutationWatch::new(&element, &init, with!((ask) move |_: Vec<web::MutationRecord>| ask()));
        let loaded = Listener::with(&element, "load", Listen::CAPTURE, with!((ask) move |_: Event| ask()));
        let fonts = element.owner_document().and_then(|document| js_sys::Reflect::get(&document, &"fonts".into()).ok());
        let fonts = fonts.filter(JsValue::is_object);
        if let Some(ready) = fonts.as_ref().and_then(|fonts| js_sys::Reflect::get(fonts, &"ready".into()).ok()) {
            let ask = ask.clone();
            view::spawn(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(ready.unchecked_into::<js_sys::Promise>()).await;
                ask();
            });
        }
        let fonts = fonts.map(|fonts| Listener::new(fonts.unchecked_ref(), "loadingdone", move |_: Event| ask()));
        Some(move || drop((check, resized, changed, loaded, fonts)))
    });
    is_overflowing.get()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OverflowAxis {
    #[default]
    Horizontal,
    Vertical,
    Both,
}

/// Whether what is in the element needs more room than it has; follows its size, not its content.
pub fn use_element_overflow(element: Option<Element>, axis: OverflowAxis) -> bool {
    let is_overflowing = use_state(|| false);
    use_effect((element.clone(), axis), move || {
        let Some(element) = element else {
            is_overflowing.set(false);
            return None;
        };
        let frame = Rc::new(RefCell::new(None::<Frame>));
        let ask = with!((element, frame) move || {
            if frame.borrow().is_some() {
                return;
            }
            let own = Rc::downgrade(&frame);
            let next = Frame::next(with!((element) move |_| {
                let done = own.upgrade().and_then(|frame| frame.take());
                let (horizontal, vertical) = (axis != OverflowAxis::Vertical, axis != OverflowAxis::Horizontal);
                is_overflowing.set(overflows(&element, horizontal, vertical));
                drop(done);
            }));
            frame.replace(Some(next));
        });
        ask();
        let resized = observe_resize(&element, move |_| ask());
        Some(move || {
            drop(resized);
            frame.take();
        })
    });
    is_overflowing.get()
}
