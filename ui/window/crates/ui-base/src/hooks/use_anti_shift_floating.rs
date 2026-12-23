// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useAntiShiftFloating.ts

use crate::floating::elements::visual_viewport_of;
use crate::floating::*;
use crate::popover::{PopoutResizePositionSession, PopoutResizePositionOffset};
use crate::utils::positioning::adaptive_padding;
use crate::utils::{app_zoom_css_px, later};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::prelude::*;
use view::web::{Document, Element, Window};

#[derive(Clone, Copy, PartialEq)]
pub struct AntiShiftOptions {
    pub placement: Placement,
    pub offset_main_axis: f64,
    pub offset_cross_axis: f64,
    pub should_auto_update: bool,
    pub should_observe_floating_resize: bool,
    pub constrain_height: bool,
    pub ignore_titlebar_boundary: bool,
}
impl Default for AntiShiftOptions {
    fn default() -> Self {
        Self {
            placement: Placement::BOTTOM,
            offset_main_axis: 8.0,
            offset_cross_axis: 0.0,
            should_auto_update: true,
            should_observe_floating_resize: true,
            constrain_height: false,
            ignore_titlebar_boundary: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AntiShiftState {
    pub x: f64,
    pub y: f64,
    pub is_ready: bool,
    /// How far it was moved away by resizing it.
    pub offset: PopoutResizePositionOffset,
    /// The side it stands on in the end.
    pub placement: Placement,
}

#[derive(Clone, PartialEq)]
pub struct AntiShiftFloating {
    pub node: Ref<Option<HtmlElement>>,
    /// `ref=` of what is placed.
    pub set_floating: Callback<Option<Element>>,
    pub state: AntiShiftState,
    pub update_position: Callback,
    pub begin_manual_positioning: Callback<(), PopoutResizePositionSession>,
}
impl AntiShiftFloating {
    pub fn style(&self) -> Style {
        style! {
            "position" => "fixed",
            "left" => app_zoom_css_px(self.state.x + self.state.offset.x),
            "top" => app_zoom_css_px(self.state.y + self.state.offset.y),
        }
    }
}

pub fn native_titlebar_inset(document: &Document) -> f64 {
    let titlebar = document.query_selector("[data-native-titlebar]").ok().flatten();
    let rect = titlebar.map(|titlebar| titlebar.get_bounding_client_rect());
    match rect {
        Some(rect) if rect.height() > 0.0 && rect.bottom() > 0.0 => rect.bottom().max(0.0),
        _ => 0.0,
    }
}

pub fn boundary_padding(document: &Document, base: f64) -> Sides {
    Sides { top: native_titlebar_inset(document) + base, ..Sides::all(base) }
}

fn clamp_to_viewport(x: f64, y: f64, floating: &HtmlElement, window: &Window, padding: Sides) -> (f64, f64) {
    let rect = floating.get_bounding_client_rect();
    let Some(shown) = visual_viewport_of(window) else { return (x, y) };
    let first = (shown.offset_left() + padding.left, shown.offset_top() + padding.top);
    let last_x = first.0.max(shown.offset_left() + shown.width() - padding.right - rect.width());
    let last_y = first.1.max(shown.offset_top() + shown.height() - padding.bottom - rect.height());
    (x.max(first.0).min(last_x), y.max(first.1).min(last_y))
}

/// Calls `run` in the frame after the window changed its size or (with `scrolls`) anything was scrolled.
fn watch_page(document: &Document, scrolls: bool, run: impl Fn() + 'static) -> Vec<Listener> {
    let frame = Rc::new(RefCell::new(None::<Frame>));
    let run = Rc::new(run);
    let changed = move |_: web::Event| {
        if frame.borrow().is_none() {
            let (run, kept) = (run.clone(), Rc::downgrade(&frame));
            *frame.borrow_mut() = Some(Frame::next(move |_| {
                if let Some(frame) = kept.upgrade() {
                    later(frame.take());
                    run();
                }
            }));
        }
    };
    let mut listeners = Vec::new();
    if scrolls {
        let how = Listen { capture: true, passive: Some(true), once: false };
        listeners.push(Listener::with(document, "scroll", how, changed.clone()));
    }
    if let Some(window) = document.default_view() {
        listeners.push(Listener::new(&window, "resize", changed));
    }
    listeners
}

fn is_connected(target: &Reference) -> bool {
    target.element().is_none_or(|element| element.is_connected())
}

fn initial_guess(target: &Reference, options: &AntiShiftOptions) -> (f64, f64) {
    let (rect, Placement { side, align }) = (target.rect(), options.placement);
    let (main, cross) = (options.offset_main_axis, options.offset_cross_axis);
    let along = |start: f64, size: f64| cross + match align {
        Some(Align::Start) => start,
        Some(Align::End) => start + size,
        None => start + size / 2.0,
    };
    match side {
        Side::Right => (rect.right() + main, along(rect.y, rect.height)),
        Side::Left => (rect.left() - main, along(rect.y, rect.height)),
        Side::Bottom => (along(rect.x, rect.width), rect.bottom() + main),
        Side::Top => (along(rect.x, rect.width), rect.top() - main),
    }
}

/// What does not need to be drawn.
#[derive(Clone, Copy)]
struct Kept {
    node: Ref<Option<HtmlElement>>,
    state: State<AntiShiftState>,
    frame: Ref<Option<Frame>>,
    pending: Ref<bool>,
    /// The resizing that is going on.
    session: Ref<Option<u32>>,
    revision: Ref<u32>,
    base: Ref<(f64, f64)>,
    offset: Ref<PopoutResizePositionOffset>,
    absolute: Ref<Option<(f64, f64)>>,
}

impl Kept {
    fn place(self, target: &Reference, options: &AntiShiftOptions) {
        let Some(floating) = self.node.get() else { return };
        if self.session.get().is_some() {
            self.pending.set(true);
            return;
        }
        self.pending.set(false);
        let Some(document) = floating.owner_document() else { return };
        let Some(window) = document.default_view() else { return };
        let least = adaptive_padding(&window).max(6.0);
        let padding =
            if options.ignore_titlebar_boundary { Sides::all(least) } else { boundary_padding(&document, least) };
        let mut middleware = vec![
            Offset { main_axis: options.offset_main_axis, cross_axis: options.offset_cross_axis, ..Offset::default() }.into(),
            flip(Overflow::padding(padding)),
            Shift { overflow: Overflow::padding(padding), cross_axis: true, ..Shift::default() }.into(),
        ];
        if options.constrain_height {
            middleware.push(size(Overflow::padding(padding), |placing, room| {
                let css = placing.floating.unchecked_ref::<HtmlElement>().style();
                let _ = css.set_property("max-width", &app_zoom_css_px(room.width.max(0.0)));
                let _ = css.set_property("max-height", &app_zoom_css_px(room.height.max(0.0)));
                let _ = css.set_property("overflow-x", "hidden");
                let _ = css.set_property("overflow-y", "auto");
                let _ = css.set_property("overscroll-behavior", "contain");
            }));
        }
        let at = compute_position(target, &floating, options.placement, Strategy::Absolute, &middleware);
        let clamp = |x, y| clamp_to_viewport(x, y, &floating, &window, padding);
        let base = clamp(at.x, at.y);
        let offset = self.offset.get();
        let wanted = self.absolute.take().unwrap_or((base.0 + offset.x, base.1 + offset.y));
        let safe = clamp(wanted.0, wanted.1);
        let offset = PopoutResizePositionOffset { x: safe.0 - base.0, y: safe.1 - base.1 };
        self.base.set(base);
        self.offset.set(offset);
        let css = floating.style();
        let _ = css.set_property("left", &app_zoom_css_px(safe.0));
        let _ = css.set_property("top", &app_zoom_css_px(safe.1));
        let _ = css.set_property("visibility", "visible");
        self.state.set(AntiShiftState { x: base.0, y: base.1, is_ready: true, offset, placement: at.placement });
    }

    fn request(self, place: &Callback) {
        self.pending.set(true);
        if self.session.get().is_some() || self.frame.with(Option::is_some) || self.node.with(Option::is_none) {
            return;
        }
        let place = place.clone();
        self.frame.set(Some(Frame::next(move |_| {
            later(self.frame.take());
            self.pending.set(false);
            place.run();
        })));
    }

    fn unplace(self) {
        self.state.update(|state| {
            state.is_ready = false;
            state.offset = PopoutResizePositionOffset::default();
        });
    }

    fn begin(self, request: Ref<Option<Callback>>) -> PopoutResizePositionSession {
        let id = self.revision.get() + 1;
        self.revision.set(id);
        self.session.set(Some(id));
        self.pending.set(false);
        later(self.frame.take());
        let (from, base) = (self.offset.get(), self.base.get());
        let publish = move |by: PopoutResizePositionOffset| {
            if self.session.get() != Some(id) {
                return false;
            }
            let offset = PopoutResizePositionOffset { x: from.x + by.x, y: from.y + by.y };
            self.offset.set(offset);
            self.absolute.set(Some((base.0 + offset.x, base.1 + offset.y)));
            if untracked(|| self.state.with(|state| state.offset != offset)) {
                self.state.update(|state| state.offset = offset);
            }
            true
        };
        let is_finished = Cell::new(false);
        PopoutResizePositionSession {
            update_offset: Callback::new(move |by| {
                publish(by);
            }),
            finish: Callback::new(move |by| {
                if !is_finished.get() && publish(by) {
                    is_finished.set(true);
                    self.session.set(None);
                    self.pending.set(true);
                    if let Some(request) = request.get() {
                        request.run();
                    }
                }
            }),
        }
    }
}

/// Places something beside `target` and keeps it there without jumps while its content loads or the page scrolls.
pub fn use_anti_shift_floating(target: Option<Reference>, options: AntiShiftOptions) -> AntiShiftFloating {
    let guess = use_ref(|| target.as_ref().map_or((-9999.0, -9999.0), |target| initial_guess(target, &options))).get();
    let kept = Kept {
        node: use_ref(|| None),
        state: use_state(|| AntiShiftState {
            x: guess.0,
            y: guess.1,
            is_ready: false,
            offset: PopoutResizePositionOffset::default(),
            placement: options.placement,
        }),
        frame: use_ref(|| None),
        pending: use_ref(|| false),
        session: use_ref(|| None),
        revision: use_ref(|| 0),
        base: use_ref(|| guess),
        offset: use_ref(PopoutResizePositionOffset::default),
        absolute: use_ref(|| None),
    };
    let element = use_state(|| None::<HtmlElement>);
    let set_floating = use_callback((), move |node: Option<Element>| {
        let node: Option<HtmlElement> = node.map(JsCast::unchecked_into);
        kept.node.set(node.clone());
        element.set(node);
    });
    let request = use_ref(|| None::<Callback>);
    let AntiShiftOptions { placement, offset_main_axis, offset_cross_axis, constrain_height, .. } = options;
    let deps = (target.clone(), placement, offset_main_axis, offset_cross_axis, constrain_height);
    let place = use_callback(deps, with!((target) move |()| {
        let Some(target) = &target else { return };
        kept.place(target, &options);
        if kept.pending.get() && kept.session.get().is_none() {
            if let Some(request) = request.get() {
                request.run();
            }
        }
    }));
    let update_position = use_callback(place.clone(), with!((place) move |()| kept.request(&place)));
    request.set(Some(update_position.clone()));
    let begin_manual_positioning = use_callback((), move |()| kept.begin(request));
    let AntiShiftOptions { should_auto_update, should_observe_floating_resize: observes, .. } = options;
    let deps = (target.clone(), element.get(), should_auto_update, observes, update_position.clone());
    use_layout_effect(deps, with!((update_position) move || {
        let both = target.filter(is_connected).zip(untracked(|| element.get()));
        let Some((target, floating)) = both else {
            kept.unplace();
            return Cleanup::NONE;
        };
        update_position.run();
        let document = floating.owner_document().unwrap_or_else(dom::document);
        let update = with!((update_position) move || update_position.run());
        let (mut updating, mut watching, mut resizes) = (None, Vec::new(), None);
        if should_auto_update {
            let how = AutoUpdate { ancestor_scroll: false, ancestor_resize: false, ..AutoUpdate::default() };
            updating = Some(auto_update(&target, Some(&floating), how, update));
            watching = watch_page(&document, true, move || place.run());
        } else if observes {
            resizes = Some(ResizeWatch::new(&[&floating], with!((update) move |_| update())));
            watching = watch_page(&document, false, update);
        }
        Cleanup::new(move || {
            kept.revision.set(kept.revision.get() + 1);
            kept.session.set(None);
            kept.offset.set(PopoutResizePositionOffset::default());
            kept.absolute.set(None);
            kept.pending.set(false);
            later((updating, watching, resizes, kept.frame.take()));
            kept.unplace();
        })
    }));
    AntiShiftFloating { node: kept.node, set_floating, state: kept.state.get(), update_position, begin_manual_positioning }
}
