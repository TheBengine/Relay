// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/useIncomingCallDrag.ts

use super::placement::{
    get_anchor_point, get_centred_point, get_incoming_call_bounds, pick_anchor_for_release, read_stored_anchor, read_stored_position,
    store_anchor, store_position, IncomingCallMode,
};
use ui_base::accessibility::accessibility;
use ui_base::motion::{animate, use_motion_value, MotionValue, Playing, Transition};
use ui_base::panes::{clamp_point, DragBounds, Point};
use ui_base::utils::app_zoom::app_zoom_viewport_size;
use view::dom;
use view::prelude::*;

const DRAG_THRESHOLD_SQ: f64 = 16.0;
fn snap_spring() -> Transition {
    Transition::spring(520.0, 42.0).mass(0.9)
}

#[derive(Clone, Copy)]
struct DragSession {
    pointer_id: i32,
    start_pointer: Point,
    start_position: Point,
    bounds: DragBounds,
    last: Point,
    last_time: f64,
    velocity: Point,
    dragging: bool,
}

pub struct IncomingCallDrag {
    pub x: MotionValue,
    pub y: MotionValue,
    pub placed: bool,
    pub dragging: bool,
    pub on_pointer_down: Callback<PointerEvent>,
}

/// Lives as long as the card; everything in it is shared by the handlers.
#[derive(Clone)]
struct Dragger {
    card: Ref<Option<HtmlElement>>,
    x: MotionValue,
    y: MotionValue,
    placed: State<bool>,
    dragging: State<bool>,
    session: Ref<Option<DragSession>>,
    pending: Ref<Option<(Point, f64)>>,
    frame: Ref<Option<Frame>>,
    playing: Ref<Vec<Playing>>,
    listeners: Ref<Vec<Listener>>,
}

impl Dragger {
    fn position(&self) -> Point {
        Point { x: self.x.get(), y: self.y.get() }
    }
    fn put(&self, point: Point) {
        self.x.set(point.x);
        self.y.set(point.y);
    }
    fn stop_animations(&self) {
        for playing in self.playing.replace(Vec::new()) {
            playing.stop();
        }
    }
    fn measure_bounds(&self) -> Option<DragBounds> {
        Some(get_incoming_call_bounds(app_zoom_viewport_size(&dom::document()), &self.card.get()?))
    }
    fn move_to(&self, target: Point, animated: bool) {
        self.stop_animations();
        if !animated || rx::untracked(|| accessibility().use_reduced_motion()) {
            self.put(target);
            return;
        }
        self.playing.set(vec![animate(&self.x, target.x, snap_spring()), animate(&self.y, target.y, snap_spring())]);
    }
    fn place(&self, mode: IncomingCallMode) {
        if self.session.get().is_some_and(|session| session.dragging) {
            return;
        }
        let Some(bounds) = self.measure_bounds() else { return };
        let target = match mode {
            IncomingCallMode::Free => clamp_point(read_stored_position().unwrap_or_else(|| get_centred_point(&bounds)), &bounds),
            IncomingCallMode::Snap => get_anchor_point(read_stored_anchor(), &bounds),
        };
        self.move_to(target, false);
        self.placed.set(true);
    }
    fn end_session(&self) {
        self.listeners.set(Vec::new());
        self.frame.set(None);
        self.pending.set(None);
        self.session.set(None);
        self.dragging.set(false);
    }
    fn flush_move(&self) {
        let (Some(mut session), Some((point, time))) = (self.session.get(), self.pending.replace(None)) else { return };
        let delta = Point { x: point.x - session.start_pointer.x, y: point.y - session.start_pointer.y };
        if !session.dragging {
            if delta.x * delta.x + delta.y * delta.y <= DRAG_THRESHOLD_SQ {
                return;
            }
            self.stop_animations();
            session.dragging = true;
            self.dragging.set(true);
        }
        let elapsed = (time - session.last_time).max(1.0);
        session.velocity = Point { x: (point.x - session.last.x) / elapsed * 1000.0, y: (point.y - session.last.y) / elapsed * 1000.0 };
        session.last = point;
        session.last_time = time;
        self.session.set(Some(session));
        let next = Point { x: session.start_position.x + delta.x, y: session.start_position.y + delta.y };
        self.put(clamp_point(next, &session.bounds));
    }
    fn is_of_session(&self, event: &web::PointerEvent) -> bool {
        self.session.get().is_some_and(|session| session.pointer_id == event.pointer_id())
    }
    fn pointer_moved(&self, event: &web::PointerEvent) {
        if !self.is_of_session(event) {
            return;
        }
        self.pending.set(Some((client_point(event), event.time_stamp())));
        if self.frame.with(Option::is_none) {
            let this = self.clone();
            self.frame.set(Some(Frame::next(move |_| {
                this.frame.set(None);
                this.flush_move();
            })));
        }
    }
    fn pointer_up(&self, event: &web::PointerEvent, mode: IncomingCallMode) {
        if !self.is_of_session(event) {
            return;
        }
        if self.frame.replace(None).is_some() {
            self.flush_move();
        }
        let Some(session) = self.session.get() else { return };
        let released = self.position();
        self.end_session();
        if !session.dragging {
            return;
        }
        match mode {
            IncomingCallMode::Free => {
                store_position(released);
                self.place(mode);
            }
            IncomingCallMode::Snap => {
                let anchor = pick_anchor_for_release(released, session.velocity, &session.bounds);
                store_anchor(anchor);
                self.move_to(get_anchor_point(anchor, &session.bounds), true);
            }
        }
    }
    fn pointer_down(&self, event: &PointerEvent, mode: IncomingCallMode) {
        let on_control = event.target_element().is_some_and(|target| target.closest("button, a").ok().flatten().is_some());
        if event.button() != 0 || on_control {
            return;
        }
        let Some(bounds) = self.measure_bounds() else { return };
        self.end_session();
        let point = client_point(event);
        self.session.set(Some(DragSession {
            pointer_id: event.pointer_id(),
            start_pointer: point,
            start_position: self.position(),
            bounds,
            last: point,
            last_time: event.time_stamp(),
            velocity: Point { x: 0.0, y: 0.0 },
            dragging: false,
        }));
        let window = dom::window();
        let moved = self.clone();
        let end = |kind: &'static str| {
            let this = self.clone();
            Listener::new(&window, kind, move |event: web::PointerEvent| this.pointer_up(&event, mode))
        };
        self.listeners.set(vec![
            Listener::new(&window, "pointermove", move |event: web::PointerEvent| moved.pointer_moved(&event)),
            end("pointerup"),
            end("pointercancel"),
        ]);
    }
}

fn client_point(event: &web::PointerEvent) -> Point {
    Point { x: f64::from(event.client_x()), y: f64::from(event.client_y()) }
}

pub fn use_incoming_call_drag(mode: IncomingCallMode, card: Ref<Option<HtmlElement>>) -> IncomingCallDrag {
    let dragger = Dragger {
        card,
        x: use_motion_value(0.0),
        y: use_motion_value(0.0),
        placed: use_state(|| false),
        dragging: use_state(|| false),
        session: use_ref(|| None),
        pending: use_ref(|| None),
        frame: use_ref(|| None),
        playing: use_ref(Vec::new),
        listeners: use_ref(Vec::new),
    };
    use_layout_effect(mode, with!((dragger) move || {
        dragger.end_session();
        dragger.stop_animations();
        dragger.place(mode);
    }));
    use_effect(mode, with!((dragger) move || {
        let watch = dragger.card.get().map(|card| ResizeWatch::new(&[&card], with!((dragger) move |_| dragger.place(mode))));
        let resized = Listener::new(&dom::window(), "resize", with!((dragger) move |_: web::Event| dragger.place(mode)));
        (watch, resized)
    }));
    use_effect((), with!((dragger) move || {
        move || {
            dragger.end_session();
            dragger.stop_animations();
        }
    }));
    IncomingCallDrag {
        x: dragger.x.clone(),
        y: dragger.y.clone(),
        placed: dragger.placed.get(),
        dragging: dragger.dragging.get(),
        on_pointer_down: Callback::new(move |event: PointerEvent| dragger.pointer_down(&event, mode)),
    }
}
