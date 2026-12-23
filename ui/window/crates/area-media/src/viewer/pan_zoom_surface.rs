// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/media_modal/pan_zoom/PanZoomSurface.tsx and
// usePanZoomSurface.ts, with the settings of DesktopMediaViewer in MediaViewers.tsx

use super::pan_zoom_math::*;
use css::{MediaModal as modal, PanZoomSurface as styles};
use ui_base::motion::{self, animate, use_reduced_motion, MotionStyle, MotionValue, Playing, Transition};
use ui_base::overlay::dismiss_guard::was_pointer_down_inside;
use view::prelude::*;
use web::{DomRect, HtmlElement};

const MEASURED_BOX_SELECTOR: &str = "[data-pan-zoom-measured-box]";
const MEASURED_ELEMENT_SELECTOR: &str = "img, video, canvas, svg";
const LEFT_BUTTON: i16 = 0;

#[derive(Clone, Copy, PartialEq)]
struct Pan {
    pointer: i32,
    from: Point,
    start: Point,
    moved: bool,
    on_content: bool,
    on_backdrop: bool,
    follows_pinch: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    Idle,
    Pan(Pan),
    Pinch { centroid: Point, distance: f64, start: Transform },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PanZoomTransformSnapshot {
    pub scale: f64,
    pub is_default: bool,
    pub can_zoom_in: bool,
    pub can_zoom_out: bool,
}

fn media_candidates(content: &HtmlElement) -> Vec<web::Element> {
    let measured = content.query_selector(MEASURED_BOX_SELECTOR).ok().flatten();
    let found = measured.as_ref().unwrap_or(content).query_selector_all(MEASURED_ELEMENT_SELECTOR);
    let Ok(found) = found else { return Vec::new() };
    (0..found.length()).filter_map(|at| found.item(at)).map(JsCast::unchecked_into).collect()
}

/// The largest picture inside.
fn media_rect(content: &HtmlElement) -> Option<DomRect> {
    let area = |rect: &DomRect| rect.width() * rect.height();
    let rects = media_candidates(content).into_iter().map(|one| one.get_bounding_client_rect());
    rects.filter(|rect| area(rect) > 0.0).reduce(|widest, rect| if area(&rect) > area(&widest) { rect } else { widest })
}

/// What moves and zooms the picture. Buttons outside of the surface use it too.
#[derive(Clone, Copy)]
pub struct PanZoom {
    viewport: Ref<Option<HtmlElement>>,
    content: Ref<Option<HtmlElement>>,
    /// Where it is now, and where it is on its way to.
    shown: Ref<Transform>,
    requested: Ref<Transform>,
    written: Ref<MotionValue>,
    playing: Ref<Option<Playing>>,
    metrics: Ref<Option<PanZoomMetrics>>,
    viewport_rect: Ref<Option<DomRect>>,
    gesture: Ref<Gesture>,
    pointers: Ref<Vec<(i32, Point)>>,
    refresh: Ref<Option<Frame>>,
    is_dragging: State<bool>,
    is_hovering: State<bool>,
    is_still: Ref<bool>,
    zoomed: State<bool>,
    snapshot: State<PanZoomTransformSnapshot>,
}
impl PartialEq for PanZoom {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown
    }
}

fn snapshot_of(transform: Transform) -> PanZoomTransformSnapshot {
    let can_step = |factor: f64| clamp_scale(transform.scale * factor) != transform.scale;
    PanZoomTransformSnapshot {
        scale: transform.scale,
        is_default: transform.is_default(),
        can_zoom_in: can_step(ZOOM_STEP),
        can_zoom_out: can_step(1.0 / ZOOM_STEP),
    }
}

pub fn use_pan_zoom() -> PanZoom {
    let is_still = use_reduced_motion();
    PanZoom {
        viewport: use_ref(|| None),
        content: use_ref(|| None),
        shown: use_ref(|| Transform::FITTED),
        requested: use_ref(|| Transform::FITTED),
        written: use_ref(|| MotionValue::new(Transform::FITTED.css())),
        playing: use_ref(|| None),
        metrics: use_ref(|| None),
        viewport_rect: use_ref(|| None),
        gesture: use_ref(|| Gesture::Idle),
        pointers: use_ref(Vec::new),
        refresh: use_ref(|| None),
        is_dragging: use_state(|| false),
        is_hovering: use_state(|| false),
        is_still: use_ref(|| is_still),
        zoomed: use_state(|| false),
        snapshot: use_state(|| snapshot_of(Transform::FITTED)),
    }
}

impl PanZoom {
    /// `zoomState`
    pub fn is_zoomed(self) -> bool {
        self.zoomed.get()
    }
    pub fn snapshot(self) -> PanZoomTransformSnapshot {
        self.snapshot.get()
    }
    pub fn forget_snapshot(self) {
        self.snapshot.set(snapshot_of(Transform::FITTED));
    }

    fn show(self, transform: Transform) {
        self.shown.set(transform);
        self.written.with(|written| written.set(transform.css()));
    }
    fn stop(self) {
        if let Some(playing) = self.playing.take() {
            playing.stop();
            self.requested.set(self.shown.get());
        }
    }
    fn commit(self, next: Transform) {
        self.requested.set(next);
        rx::batch(|| {
            self.zoomed.set(!is_fit(next.scale));
            self.snapshot.set(snapshot_of(next));
        });
    }

    fn measure(self) -> Option<PanZoomMetrics> {
        let (viewport, content) = self.viewport.get().zip(self.content.get())?;
        let rect = viewport.get_bounding_client_rect();
        let around = (rect.width(), rect.height());
        self.viewport_rect.set(Some(rect));
        let inverse = 1.0 / self.shown.get().scale;
        let size = match media_rect(&content) {
            Some(media) => (media.width() * inverse, media.height() * inverse),
            None => {
                let or = |size: i32, other: f64| if size > 0 { f64::from(size) } else { other };
                (or(content.offset_width(), around.0), or(content.offset_height(), around.1))
            }
        };
        let metrics = PanZoomMetrics { viewport: around, content: size };
        self.metrics.set(Some(metrics));
        Some(metrics)
    }
    fn known_metrics(self) -> Option<PanZoomMetrics> {
        self.metrics.get().or_else(|| self.measure())
    }
    fn clamp_to_metrics(self) {
        let Some(metrics) = self.measure() else { return };
        let shown = self.shown.get();
        let clamped = clamp_pan_for_scale(shown.point(), shown.scale, metrics);
        if clamped != shown.point() {
            self.show(Transform::at(shown.scale, clamped));
            self.commit(Transform::at(self.requested.get().scale, clamped));
        }
    }
    fn viewport_point(self, point: Point) -> Option<Point> {
        if self.viewport_rect.with(Option::is_none) {
            self.measure();
        }
        let rect = self.viewport_rect.get()?;
        Some(Point {
            x: point.x - rect.left() - rect.width() / 2.0,
            y: point.y - rect.top() - rect.height() / 2.0,
        })
    }

    fn glide(self, next: Transform) {
        self.stop();
        self.commit(next);
        if self.is_still.get() {
            return self.show(next);
        }
        let start = self.shown.get();
        let playing = animate(&MotionValue::new(0.0), 1.0, Transition::spring(300.0, 30.0))
            .on_update(move |progress| self.show(start.mix(next, progress)))
            .on_complete(move || {
                self.show(next);
                self.playing.set(None);
            });
        self.playing.set(Some(playing));
    }
    fn zoom_to_scale(self, scale: f64, origin: Point) {
        let Some(metrics) = self.measure() else { return };
        let requested = self.requested.get();
        self.glide(Transform::at(scale, get_anchored_zoom_point(origin, requested, scale, metrics)));
    }
    /// Out to the whole picture or in to a part of it.
    fn toggle(self, origin: Point) {
        let is_zoomed = rx::untracked(|| self.zoomed.get());
        self.zoom_to_scale(if is_zoomed { MIN_ZOOM_SCALE } else { DEFAULT_ZOOM_SCALE }, origin);
    }
    fn zoom_by(self, factor: f64) {
        let current = self.requested.get().scale;
        let next = clamp_scale(current * factor);
        if next != current {
            self.zoom_to_scale(next, Point::default());
        }
    }
    pub fn zoom_in(self) {
        self.zoom_by(ZOOM_STEP);
    }
    pub fn zoom_out(self) {
        self.zoom_by(1.0 / ZOOM_STEP);
    }
    pub fn reset(self) {
        self.glide(Transform::FITTED);
    }

    fn wheel(self, event: &web::WheelEvent) {
        if event.ctrl_key() || is_fit(self.shown.get().scale) {
            return;
        }
        let Some(metrics) = self.known_metrics() else { return };
        event.prevent_default();
        self.stop();
        let at = self.requested.get();
        let wanted = Point { x: at.x - event.delta_x(), y: at.y - event.delta_y() };
        let next = Transform::at(at.scale, clamp_pan_for_scale(wanted, at.scale, metrics));
        self.show(Transform { scale: self.shown.get().scale, ..next });
        self.commit(next);
        if self.refresh.with(Option::is_none) {
            self.refresh.set(Some(Frame::next(move |_| {
                self.refresh.set(None);
                self.measure();
            })));
        }
    }

    fn remember(self, event: &PointerEvent) -> Point {
        let point = Point { x: dom::client_x(event), y: dom::client_y(event) };
        self.pointers.update(|pointers| match pointers.iter_mut().find(|(id, _)| *id == event.pointer_id()) {
            Some(known) => known.1 = point,
            None => pointers.push((event.pointer_id(), point)),
        });
        point
    }
    /// The first two fingers: the point between them and how far they are apart.
    fn fingers(self) -> Option<(Point, f64)> {
        let pointers = self.pointers.get();
        let (first, second) = (pointers.first()?.1, pointers.get(1)?.1);
        let (first, second) = (self.viewport_point(first)?, self.viewport_point(second)?);
        Some((get_centroid(first, second), get_distance(first, second).max(1.0)))
    }

    fn pointer_down(self, event: &PointerEvent) {
        if event.button() != LEFT_BUTTON && event.pointer_type() == "mouse" {
            return;
        }
        self.measure();
        let from = self.remember(event);
        let _ = event.current_target().set_pointer_capture(event.pointer_id());
        let target = event.target_element();
        self.stop();
        let shown = self.shown.get();
        match self.pointers.with(Vec::len) {
            1 => {
                self.gesture.set(Gesture::Pan(Pan {
                    pointer: event.pointer_id(),
                    from,
                    start: shown.point(),
                    moved: false,
                    on_content: self.content.get().is_some_and(|content| content.contains(target.as_deref())),
                    on_backdrop: target.as_ref() == Some(&event.current_target()),
                    follows_pinch: false,
                }));
                self.is_dragging.set(!is_fit(shown.scale));
            }
            2 => {
                let Some((centroid, distance)) = self.fingers() else { return };
                self.gesture.set(Gesture::Pinch { centroid, distance, start: shown });
                self.is_dragging.set(true);
            }
            _ => {}
        }
    }

    fn pointer_move(self, event: &PointerEvent) {
        if !self.pointers.with(|pointers| pointers.iter().any(|(id, _)| *id == event.pointer_id())) {
            return;
        }
        let point = self.remember(event);
        let Some(metrics) = self.known_metrics() else { return };
        let scale = self.shown.get().scale;
        match self.gesture.get() {
            Gesture::Idle => {}
            Gesture::Pan(pan) => {
                let moved = pan.moved || get_distance(point, pan.from) >= TAP_MOVE_THRESHOLD;
                self.gesture.set(Gesture::Pan(Pan { moved, ..pan }));
                if is_fit(scale) {
                    return;
                }
                let wanted = Point { x: pan.start.x + point.x - pan.from.x, y: pan.start.y + point.y - pan.from.y };
                let next = clamp_pan_for_scale(wanted, scale, metrics);
                self.show(Transform::at(scale, next));
                self.commit(Transform::at(self.requested.get().scale, next));
                self.is_dragging.set(true);
            }
            Gesture::Pinch { centroid, distance, start } => {
                let Some((now, apart)) = self.fingers() else { return };
                let scale = clamp_scale(start.scale * (apart / distance));
                let along = |now: f64, before: f64, start_at: f64| now - (before - start_at) / start.scale * scale;
                let wanted = Point { x: along(now.x, centroid.x, start.x), y: along(now.y, centroid.y, start.y) };
                let next = Transform::at(scale, clamp_pan_for_scale(wanted, scale, metrics));
                self.show(next);
                self.commit(next);
            }
        }
    }

    fn pointer_up(self, event: &PointerEvent, on_backdrop_tap: &Callback) {
        self.pointers.update(|pointers| pointers.retain(|(id, _)| *id != event.pointer_id()));
        let _ = event.current_target().release_pointer_capture(event.pointer_id());
        let point = Point { x: dom::client_x(event), y: dom::client_y(event) };
        if let Gesture::Pan(pan) = self.gesture.get() {
            if pan.pointer == event.pointer_id() {
                self.is_dragging.set(false);
                self.gesture.set(Gesture::Idle);
                let moved = pan.moved || get_distance(point, pan.from) >= TAP_MOVE_THRESHOLD;
                if !moved && !pan.follows_pinch {
                    if pan.on_backdrop && !was_pointer_down_inside(self.content.get().as_deref()) {
                        return on_backdrop_tap.run();
                    }
                    if pan.on_content {
                        self.toggle(self.viewport_point(point).unwrap_or_default());
                    }
                }
            }
        }
        match self.pointers.get()[..] {
            [(pointer, from)] => {
                let shown = self.shown.get();
                self.gesture.set(Gesture::Pan(Pan {
                    pointer,
                    from,
                    start: shown.point(),
                    moved: false,
                    on_content: true,
                    on_backdrop: false,
                    follows_pinch: true,
                }));
                self.is_dragging.set(!is_fit(shown.scale));
            }
            [] => {
                self.gesture.set(Gesture::Idle);
                self.is_dragging.set(false);
            }
            _ => {}
        }
    }
    fn pointer_cancel(self, event: &PointerEvent) {
        self.pointers.update(|pointers| pointers.retain(|(id, _)| *id != event.pointer_id()));
        self.gesture.set(Gesture::Idle);
        self.is_dragging.set(false);
    }

    /// Measures again when the window, the picture or its turn changes.
    fn watch(self) -> Option<impl Sized> {
        self.measure();
        let (viewport, content) = self.viewport.get().zip(self.content.get())?;
        let turned = ["transitionend", "transitioncancel"].map(|kind| {
            let own = content.clone();
            Listener::new(&content, kind, move |event: web::TransitionEvent| {
                if event.property_name() == "transform" && event.target().as_ref() != Some(own.as_ref()) {
                    self.clamp_to_metrics();
                }
            })
        });
        let resized = Listener::new(&dom::window(), "resize", move |_: web::Event| self.clamp_to_metrics());
        let media = media_candidates(&content);
        let watched: Vec<&web::Element> = [&*viewport, &*content].into_iter().chain(&media).collect();
        let watch = ResizeWatch::new(&watched, move |_| self.clamp_to_metrics());
        Some((turned, resized, watch))
    }
}

/// `reset_key`: another picture starts fitted.
#[component]
pub fn PanZoomSurface(control: PanZoom, reset_key: Option<usize>, on_backdrop_tap: Callback, children: Node) -> Node {
    let is_dragging = control.is_dragging.get();
    let zoomed = control.is_zoomed();
    use_layout_effect(reset_key, move || control.watch().map(|watch| Cleanup::new(move || drop(watch))));
    use_effect(reset_key, move || {
        control.measure();
        control.reset();
    });
    use_effect((), move || {
        let viewport = control.viewport.get();
        let wheel = viewport.map(|on| Listener::with(&on, "wheel", Listen::ACTIVE, move |event: web::WheelEvent| control.wheel(&event)));
        move || {
            drop(wheel);
            control.stop();
            control.refresh.set(None);
        }
    });
    let cursor = match (control.is_hovering.get(), zoomed) {
        (false, _) => "default",
        (true, true) => "zoom-out",
        (true, false) => "zoom-in",
    };
    jsx! {
        <div
            data-flx="messaging.media-modal.desktop-media-viewer.pan-zoom-surface"
            ref={control.viewport}
            onPointerDown={move |e: PointerEvent| control.pointer_down(&e)}
            onPointerMove={move |e: PointerEvent| control.pointer_move(&e)}
            onPointerUp={move |e: PointerEvent| control.pointer_up(&e, &on_backdrop_tap)}
            onPointerCancel={move |e: PointerEvent| control.pointer_cancel(&e)}
            className={cx![styles::surface, modal::desktopViewerContainer]}
            style={style! { "cursor" => cursor }}
            data-zoom-state={if zoomed { "zoomed" } else { "fit" }}
            data-dragging={is_dragging.then_some("true")}
        >
            <motion::Div
                data-flx="messaging.media-modal.pan-zoom.pan-zoom-surface.content"
                ref={control.content}
                onPointerEnter={move || control.is_hovering.set(true)}
                onPointerLeave={move || control.is_hovering.set(false)}
                className={cx![styles::content, (is_dragging, styles::contentDragging), modal::desktopViewerContent]}
                style={MotionStyle::new().with("transform", &control.written.get())}
                role="img"
            >
                {children}
            </motion::Div>
        </div>
    }
}
