// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/pip_overlay/PiPOverlayInner.tsx: moving and resizing

use super::geometry::{get_titlebar_height, Room};
use crate::state::pip::{pip, PIP_DEFAULT_WIDTH};
use rx::untracked;
use ui_base::accessibility::accessibility;
use ui_base::motion::{animate, use_motion_value, MotionValue, Playing, Transition};
use ui_base::panes::{clamp_point, Corner, PaneSize, Point, ResizeEdge, ResizeStart};
use ui_base::utils::app_zoom::app_zoom_viewport_size;
use ui_base::utils::window_focus_interaction_guard::can_use_window_focused_hover_controls;
use view::dom;
use view::prelude::*;

const PIP_DRAG_THRESHOLD_SQ: f64 = 9.0;
const PIP_KEYBOARD_STEP: f64 = 16.0;
const PIP_KEYBOARD_LARGE_STEP: f64 = 64.0;

fn snap_spring() -> Transition {
    Transition::spring(520.0, 42.0).mass(0.9)
}

pub fn opposite_corner(corner: Corner) -> Corner {
    match corner {
        Corner::TopLeft => Corner::BottomRight,
        Corner::TopRight => Corner::BottomLeft,
        Corner::BottomRight => Corner::TopLeft,
        Corner::BottomLeft => Corner::TopRight,
    }
}

#[derive(Clone, Copy)]
struct DragState {
    start: Point,
    start_position: Point,
    last: Point,
    last_time: f64,
    velocity: Point,
    dragging: bool,
}

#[derive(Clone, Copy)]
enum Session {
    Drag(DragState),
    Resize(ResizeStart),
}

/// Lives as long as the pane; everything in it is shared by the handlers.
#[derive(Clone)]
pub struct Pane {
    pub x: MotionValue,
    pub y: MotionValue,
    pub width: MotionValue,
    pub is_dragging: State<bool>,
    pub resize_edge: State<Option<ResizeEdge>>,
    shown_width: State<f64>,
    shown_room: State<Room>,
    now_width: Ref<f64>,
    now_room: Ref<Room>,
    session: Ref<Option<(i32, Session)>>,
    pending: Ref<Option<(Point, f64)>>,
    frame: Ref<Option<Frame>>,
    window_frame: Ref<Option<Frame>>,
    playing: Ref<Vec<Playing>>,
    listeners: Ref<Vec<Listener>>,
}

fn read_room() -> Room {
    let (width, height) = app_zoom_viewport_size(&dom::document());
    Room { viewport: PaneSize { width, height }, titlebar_height: get_titlebar_height() }
}

fn client_point(event: &web::PointerEvent) -> Point {
    Point { x: f64::from(event.client_x()), y: f64::from(event.client_y()) }
}

impl Pane {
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
    /// Held by a pointer. A press that has not moved yet is none.
    pub fn is_held(&self) -> bool {
        self.session.get().is_some_and(|(_, session)| !matches!(session, Session::Drag(DragState { dragging: false, .. })))
    }
    fn is_resizing(&self) -> bool {
        self.session.get().is_some_and(|(_, session)| matches!(session, Session::Resize(_)))
    }
    fn snap(&self, target: Point, immediate: bool) {
        self.stop_animations();
        if immediate || untracked(|| accessibility().use_reduced_motion()) {
            return self.put(target);
        }
        self.playing.set(vec![animate(&self.x, target.x, snap_spring()), animate(&self.y, target.y, snap_spring())]);
    }
    fn snap_to_corner(&self, corner: Corner, immediate: bool) {
        self.snap(self.now_room.get().corner(corner, self.now_width.get()), immediate);
    }
    /// The window has another size.
    fn reconcile_geometry(&self) {
        let room = read_room();
        let preferred = if self.is_resizing() { self.now_width.get() } else { untracked(|| pip().width()) };
        let width = room.clamp_width(preferred);
        self.now_width.set(width);
        self.now_room.set(room);
        if !self.is_resizing() {
            self.width.set(width);
        }
        if !self.is_held() {
            self.put(clamp_point(self.position(), &room.bounds(width)));
        }
        self.shown_room.set(room);
        self.shown_width.set(width);
    }
    fn flush_move(&self) {
        let (Some((pointer, session)), Some((point, time))) = (self.session.get(), self.pending.replace(None)) else { return };
        let mut state = match session {
            Session::Resize(start) => {
                let resized = self.now_room.get().resize(&start, point);
                self.width.set(resized.width);
                self.now_width.set(resized.width);
                return self.put(resized.offset);
            }
            Session::Drag(state) => state,
        };
        let delta = Point { x: point.x - state.start.x, y: point.y - state.start.y };
        if !state.dragging {
            if delta.x * delta.x + delta.y * delta.y <= PIP_DRAG_THRESHOLD_SQ {
                return;
            }
            self.stop_animations();
            state.dragging = true;
            self.is_dragging.set(true);
        }
        let elapsed = (time - state.last_time).max(1.0);
        state.velocity = Point { x: (point.x - state.last.x) / elapsed * 1000.0, y: (point.y - state.last.y) / elapsed * 1000.0 };
        state.last = point;
        state.last_time = time;
        self.session.set(Some((pointer, Session::Drag(state))));
        let next = Point { x: state.start_position.x + delta.x, y: state.start_position.y + delta.y };
        self.put(clamp_point(next, &self.now_room.get().bounds(self.now_width.get())));
    }
    fn is_of_session(&self, event: &web::PointerEvent) -> bool {
        self.session.get().is_some_and(|(pointer, _)| pointer == event.pointer_id())
    }
    fn pointer_moved(&self, event: &web::PointerEvent) {
        if !self.is_of_session(event) {
            return;
        }
        event.prevent_default();
        self.pending.set(Some((client_point(event), event.time_stamp())));
        if self.frame.with(Option::is_none) {
            let this = self.clone();
            self.frame.set(Some(Frame::next(move |_| {
                this.frame.set(None);
                this.flush_move();
            })));
        }
    }
    fn pointer_up(&self, event: &web::PointerEvent) {
        if !self.is_of_session(event) {
            return;
        }
        if self.frame.replace(None).is_some() {
            self.flush_move();
        }
        let session = self.session.get();
        self.let_go();
        match session {
            Some((_, Session::Resize(_))) => {
                event.prevent_default();
                let width = self.now_width.get();
                self.resize_edge.set(None);
                self.shown_width.set(width);
                pip().set_width(width);
                self.snap_to_corner(untracked(|| pip().corner()), false);
            }
            Some((_, Session::Drag(state))) if state.dragging => {
                event.prevent_default();
                self.is_dragging.set(false);
                let corner = self.now_room.get().corner_on_release(self.position(), state.velocity, self.now_width.get());
                pip().set_corner(corner);
                self.snap_to_corner(corner, false);
            }
            _ => {}
        }
    }
    fn let_go(&self) {
        self.listeners.set(Vec::new());
        self.frame.set(None);
        self.pending.set(None);
        self.session.set(None);
    }
    fn hold(&self, event: &PointerEvent, session: Session) {
        self.let_go();
        self.session.set(Some((event.pointer_id(), session)));
        let window = dom::window();
        let moved = self.clone();
        let end = |kind: &'static str| {
            let this = self.clone();
            Listener::new(&window, kind, move |event: web::PointerEvent| this.pointer_up(&event))
        };
        self.listeners.set(vec![
            Listener::new(&window, "pointermove", move |event: web::PointerEvent| moved.pointer_moved(&event)),
            end("pointerup"),
            end("pointercancel"),
        ]);
    }
    pub fn start_resize(&self, edge: ResizeEdge, event: &PointerEvent) {
        if event.button() != 0 || !can_use_window_focused_hover_controls() {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        self.stop_animations();
        self.resize_edge.set(Some(edge));
        let (pointer, at) = (client_point(event), self.position());
        self.hold(event, Session::Resize(ResizeStart {
            edge,
            start_width: self.now_width.get(),
            pointer_start_x: pointer.x,
            pointer_start_y: pointer.y,
            pane_start_x: at.x,
            pane_start_y: at.y,
        }));
    }
    pub fn start_drag(&self, event: &PointerEvent) {
        if event.button() != 0 || !can_use_window_focused_hover_controls() || self.is_resizing() {
            return;
        }
        let on = |target: web::Element| target.closest("button, [data-pip-no-drag=\"true\"]").ok().flatten().is_some();
        if event.target_element().is_some_and(on) {
            return;
        }
        let start = client_point(event);
        self.hold(event, Session::Drag(DragState {
            start,
            start_position: self.position(),
            last: start,
            last_time: event.time_stamp(),
            velocity: Point::default(),
            dragging: false,
        }));
    }
    fn apply_width(&self, width: f64) {
        if self.is_held() {
            return;
        }
        let width = self.now_room.get().clamp_width(width);
        self.now_width.set(width);
        self.width.set(width);
        self.shown_width.set(width);
        pip().set_width(width);
        self.snap_to_corner(untracked(|| pip().corner()), true);
    }
    pub fn reset_width(&self) {
        self.apply_width(PIP_DEFAULT_WIDTH);
    }
    /// `handleGripKeyDown`
    pub fn grip_key_down(&self, event: &KeyboardEvent, grip: Corner) {
        let step = if event.shift_key() { PIP_KEYBOARD_LARGE_STEP } else { PIP_KEYBOARD_STEP };
        let across = if grip.edge().has_right() { step } else { -step };
        let down = if grip.edge().has_bottom() { step } else { -step };
        let delta = match event.key().as_str() {
            "ArrowRight" => across,
            "ArrowLeft" => -across,
            "ArrowDown" => down,
            "ArrowUp" => -down,
            _ => return,
        };
        event.prevent_default();
        event.stop_propagation();
        self.apply_width(self.now_width.get() + delta);
    }
}

pub fn use_pane(corner: Corner) -> Pane {
    let first_room = use_memo((), read_room);
    let shown_width = use_state(|| first_room.clamp_width(untracked(|| pip().width())));
    let shown_room = use_state(|| first_room);
    let (width, room) = (shown_width.get(), shown_room.get());
    let start = room.corner(corner, width);
    let pane = Pane {
        x: use_motion_value(start.x),
        y: use_motion_value(start.y),
        width: use_motion_value(width),
        is_dragging: use_state(|| false),
        resize_edge: use_state(|| None),
        shown_width,
        shown_room,
        now_width: use_ref(|| width),
        now_room: use_ref(|| room),
        session: use_ref(|| None),
        pending: use_ref(|| None),
        frame: use_ref(|| None),
        window_frame: use_ref(|| None),
        playing: use_ref(Vec::new),
        listeners: use_ref(Vec::new),
    };
    use_layout_effect((corner, width, room), with!((pane) move || {
        if !pane.is_held() {
            pane.snap(room.corner(corner, width), false);
        }
    }));
    use_layout_effect((width, room), with!((pane) move || {
        if !pane.is_held() {
            pane.put(clamp_point(pane.position(), &room.bounds(width)));
        }
    }));
    use_effect((), with!((pane) move || {
        let resized = with!((pane) move || {
            if pane.window_frame.with(Option::is_none) {
                let this = pane.clone();
                pane.window_frame.set(Some(Frame::next(move |_| {
                    this.window_frame.set(None);
                    this.reconcile_geometry();
                })));
            }
        });
        let window = dom::window();
        let on = |target: &web::EventTarget, kind: &'static str| Listener::new(target, kind, with!((resized) move |_: web::Event| resized()));
        let mut listeners = vec![on(&window, "resize")];
        let shown = js_sys::Reflect::get(&window, &"visualViewport".into()).ok();
        if let Some(shown) = shown.and_then(|shown| shown.dyn_into::<web::EventTarget>().ok()) {
            listeners.extend([on(&shown, "resize"), on(&shown, "scroll")]);
        }
        listeners.push(Listener::new(&dom::document(), "visibilitychange", with!((resized) move |_: web::Event| {
            if !dom::document().hidden() {
                resized();
            }
        })));
        let root = dom::document().document_element();
        let watch = root.map(|root| ResizeWatch::new(&[&root], with!((resized) move |_| resized())));
        resized();
        move || {
            drop((listeners, watch));
            pane.window_frame.set(None);
            pane.let_go();
            pane.stop_animations();
        }
    }));
    pane
}
